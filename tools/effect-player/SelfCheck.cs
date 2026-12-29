using System.IO.Hashing;
using System.Text;
using ValvePak;

namespace Dmb.EffectPlayer;

/// <summary>
/// <c>self-check --out &lt;folder&gt;</c>: how game files are copied out of their packages, on a small package
/// made in the folder. Needs neither the game nor OpenGL.
/// </summary>
static class SelfCheck
{
    const string Large = "check/large.bin";
    const string Small = "check/small.bin";

    public static int Run(string folder)
    {
        var failures = new List<string>();
        void Check(bool ok, string what)
        {
            if (!ok)
            {
                failures.Add(what);
            }
        }

        var large = new byte[3_000_000];
        new Random(1).NextBytes(large);
        var small = large[..5000];
        var game = Path.Combine(folder, "game");
        var cache = Path.Combine(folder, "cache");
        Directory.CreateDirectory(game);
        var directory = Path.Combine(game, "pak01_dir.vpk");
        var chunk = Path.Combine(game, "pak01_000.vpk");
        byte[] whole = [.. large, .. small];
        File.WriteAllBytes(chunk, whole);
        File.WriteAllBytes(directory, DirectoryOf(large, small));
        byte[]? All(Stream? stream)
        {
            if (stream == null)
            {
                return null;
            }

            using var copy = new MemoryStream();
            stream.Position = 0;
            stream.CopyTo(copy);
            return copy.ToArray();
        }

        // What a file left behind by a computer that lost power looks like.
        Directory.CreateDirectory(cache);
        var left = Path.Combine(cache, "game-files-1.tmp");
        File.WriteAllBytes(left, small);

        using (var package = PackageRelease.ReadInMemory(directory))
        {
            var entry = package.FindEntry(Large)!;
            Check(PackageRelease.IsInChunk(entry), "the check's own package has no chunk file");
            var copies = new CopyFile(cache);
            Check(!File.Exists(left), "a file left behind was not removed");
            using (var first = copies.Open(package, entry, out _))
            {
                Check(first != null, "no copy in the file");

                // The game's file can be replaced, renamed and deleted while the copy is in use.
                try
                {
                    File.WriteAllBytes(chunk + ".new", new byte[whole.Length]);
                    File.Move(chunk + ".new", chunk, overwrite: true);
                    File.Move(chunk, chunk + ".old");
                    File.Delete(chunk + ".old");
                }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException)
                {
                    Check(false, $"an update was refused: {e.Message}");
                }

                Check(All(first)?.AsSpan().SequenceEqual(large) == true, "the copy changed with the game's file");
                using var second = copies.Open(package, entry, out _);
                Check(All(second)?.AsSpan().SequenceEqual(large) == true, "the second view differs");
                Check(copies.Length == large.Length, "the same file was copied twice");
            }

            copies.Dispose();
            Check(Directory.GetFiles(cache).Length == 0, "the copies stayed on the disk");
        }

        // Read by a directory that is out of date: never other bytes, always the reason.
        void Refused(string what, Action change)
        {
            File.WriteAllBytes(chunk, whole);
            using var loader = new EffectLoader(null, directory, new CollectingLogger(echo: false), cache);
            using (var stream = loader.GetFileStream(Small))
            {
                Check(All(stream)?.AsSpan().SequenceEqual(small) == true, $"{what}: wrong bytes before the change");
            }

            Check(loader.Changed == null, $"{what}: a change before there was one");
            change();
            Check(loader.GetFileStream(Large) == null, $"{what}: bytes were handed out");
            Check(loader.LoadFile(Large) == null, $"{what}: a resource was handed out");
            Check(loader.Changed != null, $"{what}: not noticed");
            try
            {
                loader.ThrowIfChanged();
                Check(false, $"{what}: no error");
            }
            catch (GameFilesChangedException)
            {
            }
        }

        Refused("other bytes", () => File.WriteAllBytes(chunk, [.. whole.Select(b => (byte)~b)]));
        Refused("a shorter file", () => File.WriteAllBytes(chunk, whole[..1000]));
        Refused("a missing file", () => File.Delete(chunk));

        foreach (var failure in failures)
        {
            Console.Error.WriteLine(failure);
        }

        Console.WriteLine(failures.Count == 0 ? "self-check ok" : $"self-check: {failures.Count} failed");
        return failures.Count == 0 ? ExitCodes.Ok : ExitCodes.Failure;
    }

    /// <summary>
    /// The directory file (version 1) of the two files, one after the other in chunk 0. Written here
    /// because the library's own writer would bring a package into the shipped file that nothing else uses.
    /// </summary>
    static byte[] DirectoryOf(byte[] large, byte[] small)
    {
        using var tree = new MemoryStream();
        using var writer = new BinaryWriter(tree);
        void Text(string value)
        {
            writer.Write(Encoding.ASCII.GetBytes(value));
            writer.Write((byte)0);
        }

        void Entry(string name, byte[] bytes, int offset)
        {
            Text(name);
            writer.Write(Crc32.HashToUInt32(bytes));
            writer.Write((ushort)0); // no preload bytes
            writer.Write((ushort)0); // chunk 0
            writer.Write(offset);
            writer.Write(bytes.Length);
            writer.Write((ushort)0xFFFF);
        }

        Text("bin");
        Text("check");
        Entry("large", large, 0);
        Entry("small", small, large.Length);
        Text(""); // end of the names, the folders and the types
        Text("");
        Text("");
        return [.. BitConverter.GetBytes(0x55AA1234), .. BitConverter.GetBytes(1), .. BitConverter.GetBytes((int)tree.Length), .. tree.ToArray()];
    }
}
