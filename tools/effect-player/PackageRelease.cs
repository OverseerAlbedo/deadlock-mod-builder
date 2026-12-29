using System.Buffers;
using System.Collections.Concurrent;
using System.Diagnostics.CodeAnalysis;
using System.IO.Hashing;
using Microsoft.Win32.SafeHandles;
using ValvePak;

namespace Dmb.EffectPlayer;

/// <summary>A game file is no longer what the directory read at the start says (see <see cref="PackageRelease"/>).</summary>
sealed class GameFilesChangedException() : Exception("The game's files changed since the effect player started.");

/// <summary>
/// Reads the game's packages without holding any of their files, so a game update can replace,
/// rename or delete each of them while the player runs.
///
/// ValvePak 7.2 keeps the file a package was read from open for the package's life, and each
/// numbered chunk file open from its first read until the package is disposed; its streams are
/// memory-mapped views of those files (<c>GameFileLoader.GetFileStream</c>, used by every resource
/// it loads). Both are opened without <c>FileShare.Delete</c>, which refuses an update.
///
/// A directory file is therefore read into memory (<see cref="ReadInMemory"/>), and a file in a
/// numbered chunk is copied out of it: the chunk is open only while its bytes are read, and what is
/// loaded stays whole whatever happens to the game's files afterwards. The library keeps the bytes
/// of every resource it caches, so the copies go to the player's own file (<see cref="CopyFile"/>)
/// where it has one, else to memory (<see cref="TryCopyOut"/>).
///
/// The directory in memory then goes on naming places in files that an update may have replaced.
/// Every copy is checked against the length and checksum the directory gives: a file that does not
/// match is never used, and the player says so (<see cref="EffectLoader.Changed"/>).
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

    /// <summary>The archive index of an entry whose bytes are in the directory file itself.</summary>
    const ushort InDirectoryFile = 0x7FFF;

    /// <summary>How much of a chunk file is read at a time.</summary>
    const int Block = 1 << 20;

    /// <summary>Copies already made, while something still uses them.</summary>
    static readonly ConcurrentDictionary<PackageEntry, WeakReference<PackageEntry>> Copies = new(ReferenceEqualityComparer.Instance);

    /// <summary>Takes the next part of a file.</summary>
    public delegate void Sink(ReadOnlySpan<byte> part);

    /// <summary>Whether the entry's bytes are in a numbered chunk file (the others came with the directory).</summary>
    public static bool IsInChunk(PackageEntry entry) => entry.ArchiveIndex != InDirectoryFile && entry.Length > 0;

    /// <summary>
    /// Reads the entry from its chunk file, which is closed again before this returns. False, with
    /// the reason, when the chunk file is missing, too short, or holds other bytes than the directory
    /// says; what the sink got is then worth nothing.
    /// </summary>
    public static bool TryRead(Package package, PackageEntry entry, Sink sink, [NotNullWhen(false)] out string? problem)
    {
        problem = null;
        var chunk = package.GetChunkFilePath(entry.ArchiveIndex);
        var sum = new Crc32();
        if (entry.SmallData is { Length: > 0 } preload)
        {
            sum.Append(preload);
            sink(preload);
        }

        var buffer = ArrayPool<byte>.Shared.Rent((int)Math.Min(entry.Length, Block));
        try
        {
            using var file = Open(chunk);
            long offset = entry.Offset;
            var left = (long)entry.Length;
            while (left > 0)
            {
                var read = Read(file, buffer.AsSpan(0, (int)Math.Min(left, buffer.Length)), offset);
                if (read == 0)
                {
                    problem = $"{Path.GetFileName(chunk)} is too short for {entry.GetFullPath()}";
                    return false;
                }

                sum.Append(buffer.AsSpan(0, read));
                sink(buffer.AsSpan(0, read));
                left -= read;
                offset += read;
            }
        }
        catch (ChunkException e)
        {
            problem = $"{Path.GetFileName(chunk)} could not be read for {entry.GetFullPath()} ({e.InnerException!.GetType().Name})";
            return false;
        }
        finally
        {
            ArrayPool<byte>.Shared.Return(buffer);
        }

        if (sum.GetCurrentHashAsUInt32() != entry.CRC32)
        {
            problem = $"{Path.GetFileName(chunk)} holds other bytes for {entry.GetFullPath()}";
            return false;
        }

        return true;
    }

    /// <summary>Set apart from what the sink may throw.</summary>
    sealed class ChunkException(Exception inner) : Exception(null, inner);

    static SafeFileHandle Open(string chunk)
    {
        try
        {
            return File.OpenHandle(chunk, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            throw new ChunkException(e);
        }
    }

    static int Read(SafeFileHandle file, Span<byte> into, long offset)
    {
        try
        {
            return RandomAccess.Read(file, into, offset);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            throw new ChunkException(e);
        }
    }

    /// <summary>
    /// The entry with its bytes in memory. An entry of the directory file is in memory already and
    /// comes back as it is. False, with the reason, as <see cref="TryRead"/>.
    /// </summary>
    public static bool TryCopyOut(Package package, PackageEntry entry, [NotNullWhen(true)] out PackageEntry? copy, [NotNullWhen(false)] out string? problem)
    {
        problem = null;
        if (!IsInChunk(entry))
        {
            copy = entry;
            return true;
        }

        if (Copies.TryGetValue(entry, out var made) && made.TryGetTarget(out copy))
        {
            return true;
        }

        copy = null;
        var bytes = new byte[entry.TotalLength];
        var filled = 0;
        if (!TryRead(package, entry, part =>
        {
            part.CopyTo(bytes.AsSpan(filled));
            filled += part.Length;
        }, out problem))
        {
            return false;
        }

        copy = new PackageEntry
        {
            FileName = entry.FileName,
            DirectoryName = entry.DirectoryName,
            TypeName = entry.TypeName,
            CRC32 = entry.CRC32,
            SmallData = bytes,
            Length = 0,
            Offset = 0,
            ArchiveIndex = InDirectoryFile,
        };
        Copies[entry] = new WeakReference<PackageEntry>(copy);
        return true;
    }
}
