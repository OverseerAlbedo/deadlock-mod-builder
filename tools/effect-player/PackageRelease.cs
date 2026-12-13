using ValvePak;

namespace Dmb.EffectPlayer;

/// <summary>
/// Mounts the game's packages without holding their directory files.
///
/// ValvePak 7.2 keeps the file a package was read from open for the package's life, and each
/// numbered chunk file open from its first read until the package is disposed. Both are opened
/// with <c>FileShare.ReadWrite</c> but without <c>FileShare.Delete</c>: others may write them, but
/// not rename, replace or delete them, which is how a game update puts a new file in place.
///
/// A directory file is therefore read into memory (<see cref="ReadInMemory"/>) and its file closed
/// at once; the package finds its chunk files beside the path it was read from, and an entry kept
/// in the directory file itself is read from memory.
///
/// The chunk files a package has read stay open: the library hands out memory-mapped views of them
/// (<c>GameFileLoader.GetFileStream</c>, used by every resource it loads), and closing a chunk file
/// ends every view still in use, so a resource that is still reading would fail. The library has no
/// public way to close them, nor to give copies instead of views.
/// </summary>
static class PackageRelease
{
    /// <summary>
    /// Reads the directory file <paramref name="path"/> into memory as a package that finds its
    /// chunk files beside it, its entries sorted for a case-blind binary search. The file is not
    /// kept open.
    /// </summary>
    public static Package ReadInMemory(string path)
    {
        var bytes = File.ReadAllBytes(path);
        var package = new Package();
        try
        {
            package.OptimizeEntriesForBinarySearch(StringComparison.OrdinalIgnoreCase);
            package.SetFileName(path);
            package.Read(new MemoryStream(bytes, writable: false));
            return package;
        }
        catch
        {
            package.Dispose();
            throw;
        }
    }
}
