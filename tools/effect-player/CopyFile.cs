using System.IO.MemoryMappedFiles;
using Microsoft.Win32.SafeHandles;
using ValvePak;

namespace Dmb.EffectPlayer;

/// <summary>
/// One file of the player's own that holds copies of game files, each once, and gives the library
/// mapped views of them: Windows then keeps in memory only what is in use. Windows removes the file
/// when the player ends, however it ends.
/// </summary>
sealed class CopyFile : IDisposable
{
    /// <summary>Smaller files stay in memory.</summary>
    public const int Smallest = 64 * 1024;

    /// <summary>The file never grows past this, nor past half of what was free on its disk.</summary>
    const long Largest = 4L << 30;

    const string Prefix = "game-files-";

    readonly SafeFileHandle file;
    readonly Lock gate = new();
    readonly Dictionary<PackageEntry, long> places = new(ReferenceEqualityComparer.Instance);
    readonly long limit;
    long end;
    bool full;

    public CopyFile(string folder)
    {
        Directory.CreateDirectory(folder);

        // What a computer that lost power left behind. The file of a player that runs refuses this.
        foreach (var old in Directory.EnumerateFiles(folder, Prefix + "*.tmp"))
        {
            try
            {
                File.Delete(old);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException)
            {
            }
        }

        limit = Math.Min(Largest, new DriveInfo(Path.GetPathRoot(Path.GetFullPath(folder))!).AvailableFreeSpace / 2);
        var path = Path.Combine(folder, $"{Prefix}{Environment.ProcessId}.tmp");
        file = File.OpenHandle(path, FileMode.Create, FileAccess.ReadWrite, FileShare.None, FileOptions.DeleteOnClose);
        File.SetAttributes(file, FileAttributes.Temporary);
    }

    /// <summary>The bytes the file holds.</summary>
    public long Length => Interlocked.Read(ref end);

    /// <summary>
    /// A view of the entry's copy, made now when there is none. Null with a problem: the game's file
    /// is not what the directory says (<see cref="PackageRelease.TryRead"/>). Null without one: this
    /// file cannot take it (no room).
    /// </summary>
    public Stream? Open(Package package, PackageEntry entry, out string? problem)
    {
        problem = null;
        lock (gate)
        {
            try
            {
                if (!places.TryGetValue(entry, out var place))
                {
                    if (full || end + entry.TotalLength > limit)
                    {
                        return null;
                    }

                    place = end;
                    var next = place;
                    if (!PackageRelease.TryRead(package, entry, part =>
                    {
                        RandomAccess.Write(file, part, next);
                        next += part.Length;
                    }, out problem))
                    {
                        return null;
                    }

                    places[entry] = place;
                    Interlocked.Exchange(ref end, next);
                }

                using var map = MemoryMappedFile.CreateFromFile(file, null, 0, MemoryMappedFileAccess.Read, HandleInheritability.None, leaveOpen: true);
                return map.CreateViewStream(place, entry.TotalLength, MemoryMappedFileAccess.Read);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException)
            {
                full = true;
                return null;
            }
        }
    }

    public void Dispose() => file.Dispose();
}
