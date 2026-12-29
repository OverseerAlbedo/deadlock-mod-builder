using System.Collections.Concurrent;
using System.Reflection;
using Microsoft.Extensions.Logging;
using ValvePak;
using ValveResourceFormat;
using ValveResourceFormat.IO;

namespace Dmb.EffectPlayer;

/// <summary>
/// File loader for one game package and an optional overlay package.
///
/// The overlay is the loader's current package, so files in it win over the game's. The game's
/// package is added as the only search package: the game's gameinfo.gi is read for its settings
/// (tone mapping and game identity) but its search paths are not mounted, because they list the
/// addons folder and would load installed mods over the game's own files.
///
/// <see cref="GameOnly"/> hides the overlay for the duration of a scope, which is how the game's
/// version of an effect is built next to the edited one from the same loader.
/// </summary>
sealed class EffectLoader : GameFileLoader
{
    /// <summary>Every file looked up since the last <see cref="ResetResolved"/>, with where it came from,
    /// while the overlay is in force.</summary>
    public ConcurrentDictionary<string, string> Resolved { get; } = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>The same, for lookups made inside a <see cref="GameOnly"/> scope.</summary>
    public ConcurrentDictionary<string, string> ResolvedGame { get; } = new(StringComparer.OrdinalIgnoreCase);

    public string? GameInfoPath { get; }

    readonly HashSet<Package> gamePackages = [];
    readonly CopyFile? copies;

    /// <summary>How much of the game's files is kept in the player's own file.</summary>
    public long CopiedBytes => copies?.Length ?? 0;

    string? changed;

    /// <summary>
    /// The first game file found to differ from what the packages' directories said when they were
    /// read (a game update), or null. Such a file counts as not found and never as other bytes. The
    /// library shows its own stand-ins for what it does not find and keeps them, so from then on
    /// nothing this loader builds can be trusted: the player has to be started again.
    /// </summary>
    public string? Changed => Volatile.Read(ref changed);

    public void ThrowIfChanged()
    {
        if (Changed != null)
        {
            throw new GameFilesChangedException();
        }
    }

    /// <summary>The path the current overlay was read from, if any.</summary>
    public string? OverlayPath { get; private set; }

    int gameOnlyDepth;
    readonly ILogger log;

    /// <param name="cache">The folder for the player's own copies of game files (<see cref="CopyFile"/>);
    /// without one they are kept in memory.</param>
    public EffectLoader(Package? overlay, string gamePak, ILogger logger, string? cache = null)
        : base(overlay, null, logger)
    {
        log = logger;
        if (cache != null)
        {
            try
            {
                copies = new CopyFile(cache);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException or ArgumentException)
            {
                logger.LogWarning("No file for copies in {Cache}, they stay in memory: {Message}", cache, e.Message);
            }
        }

        OverlayPath = overlay?.FileName;
        var gameFolder = Path.GetDirectoryName(Path.GetFullPath(gamePak))!;
        var gameInfo = Path.Combine(gameFolder, "gameinfo.gi");

        if (File.Exists(gameInfo))
        {
            try
            {
                // The loader only reads gameinfo.gi while mounting its search paths; set the result directly.
                GameInfoPath = LibraryAccess.SetGameInfo(this, gameInfo) ? gameInfo : null;
            }
            catch (Exception e)
            {
                logger.LogWarning("Could not read {GameInfo}: {Message}", gameInfo, e.Message);
            }
        }

        // Every game package is mounted from memory, so its directory file is not held while the
        // player runs and a game update can replace it (PackageRelease). The loader's own
        // IsPackageMounted(path) does not know a package read from memory, so the paths are kept here.
        var mounted = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { Path.GetFullPath(gamePak) };
        Mount(gamePak);

        // The game's own shader package and the engine's core packages (textures such as blue noise,
        // shader data), mounted the way the engine mounts them after the game folder. The addons
        // folder is deliberately left out.
        var core = Path.Combine(Path.GetDirectoryName(gameFolder)!, "core");
        foreach (var extra in new[]
        {
            Path.Combine(gameFolder, "shaders_pc_dir.vpk"),
            Path.Combine(core, "pak01_dir.vpk"),
            Path.Combine(core, "shaders_pc_dir.vpk"),
        })
        {
            if (File.Exists(extra) && mounted.Add(Path.GetFullPath(extra)))
            {
                Mount(extra);
            }
        }
    }

    void Mount(string path)
    {
        var package = PackageRelease.ReadInMemory(path);
        gamePackages.Add(package);
        AddPackageToSearch(package);
    }

    /// <summary>
    /// Replaces the overlay package (or removes it with <c>null</c>). The previous package is
    /// returned, still open, so the caller can close it once nothing built from it is in use.
    /// </summary>
    public Package? SwapOverlay(Package? overlay)
    {
        var previous = CurrentPackage;
        CurrentPackage = overlay;
        OverlayPath = overlay?.FileName;
        return previous;
    }

    /// <summary>Hides the overlay until the returned scope is disposed.</summary>
    public IDisposable GameOnly()
    {
        gameOnlyDepth++;
        return new Scope(this);
    }

    sealed class Scope(EffectLoader loader) : IDisposable
    {
        bool disposed;

        public void Dispose()
        {
            if (!disposed)
            {
                disposed = true;
                loader.gameOnlyDepth--;
            }
        }
    }

    public void ResetResolved()
    {
        Resolved.Clear();
        ResolvedGame.Clear();
    }

    public override (string? PathOnDisk, Package? Package, PackageEntry? PackageEntry) FindFile(string file, bool logNotFound = true)
    {
        var found = Locate(file, logNotFound);
        if (!IsGameChunk(found.Package, found.PackageEntry))
        {
            return found;
        }

        // The library gets the file's own bytes, never a view of the game's package file.
        if (PackageRelease.TryCopyOut(found.Package!, found.PackageEntry!, out var copy, out var problem))
        {
            return (found.PathOnDisk, found.Package, copy);
        }

        Note(problem);
        return (null, null, null);
    }

    /// <summary>As the library's own, but a larger game file is read from the player's copy of it.</summary>
    public override Resource? LoadFile(string file)
    {
        if (copies == null)
        {
            return base.LoadFile(file);
        }

        var found = Locate(file, logNotFound: true);
        if (found.PathOnDisk == null && found.PackageEntry == null)
        {
            return null;
        }

        if (!IsGameChunk(found.Package, found.PackageEntry) || found.PackageEntry!.TotalLength < CopyFile.Smallest)
        {
            return base.LoadFile(file);
        }

        var view = copies.Open(found.Package!, found.PackageEntry, out var problem);
        if (view == null)
        {
            if (problem == null)
            {
                return base.LoadFile(file);
            }

            Note(problem);
            return null;
        }

        var resource = new Resource { FileName = file };
        try
        {
            resource.Read(view);
            return resource;
        }
        catch
        {
            resource.Dispose();
            throw;
        }
    }

    bool IsGameChunk(Package? package, PackageEntry? entry) =>
        package != null && entry != null && gamePackages.Contains(package) && PackageRelease.IsInChunk(entry);

    void Note(string problem)
    {
        if (Interlocked.CompareExchange(ref changed, problem, null) == null)
        {
            log.LogError("The game's files changed: {Problem}", problem);
        }
    }

    protected override void Dispose(bool disposing)
    {
        base.Dispose(disposing);
        if (disposing)
        {
            copies?.Dispose();
        }
    }

    /// <summary>Where the library finds the file; keeps the record of lookups.</summary>
    (string? PathOnDisk, Package? Package, PackageEntry? PackageEntry) Locate(string file, bool logNotFound)
    {
        var gameOnly = gameOnlyDepth > 0;
        var overlay = CurrentPackage;
        if (gameOnly)
        {
            CurrentPackage = null;
        }

        try
        {
            var found = base.FindFile(file, logNotFound);
            var source = found.PathOnDisk
                ?? (found.Package != null ? Path.GetFileName(found.Package.FileName) + (overlay != null && ReferenceEquals(found.Package, overlay) ? " (overlay)" : string.Empty) : null)
                ?? "NOT FOUND";
            (gameOnly ? ResolvedGame : Resolved).TryAdd(file, source);
            return found;
        }
        finally
        {
            if (gameOnly)
            {
                CurrentPackage = overlay;
            }
        }
    }
}
