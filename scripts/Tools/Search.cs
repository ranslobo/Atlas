global using System.IO;
global using System.Diagnostics;
global using System.Text.Json;
using System.IO.Compression;
using System.Text;
using System.Xml;

using UglyToad.PdfPig;
using UglyToad.PdfPig.DocumentLayoutAnalysis.TextExtractor;

namespace Atlas;
record Hit(string File, string Match);
record Results(List<Hit> Matches, int Scanned, int Skipped, bool Truncated);
class Search
{
    const int Limit = 2_000_000;
    readonly Dictionary<string,(long Size, DateTime Changed, string Text)> cache = new();
    int chars;
    static readonly HashSet<string> Types = new(
        ".txt .csv .tsv .md .log .json .xml .html .css .yaml .yml .toml .sql .js .ts .tsx .jsx .py .rs .cs .cpp .h .java .go .php .ps1 .pdf .docx .xlsx .pptx".Split(' '));
    static string Read(string path, string type, CancellationToken token)
    {
        using var file = File.OpenRead(path);
        if(file.Length > 64*1024*1024) throw new InvalidDataException();
        var text = new StringBuilder();
        switch(type)
        {
            case ".pdf":
                using(var pdf = PdfDocument.Open(file))
                    foreach(var page in pdf.GetPages()) {
                        token.ThrowIfCancellationRequested();
                        text.AppendLine(ContentOrderTextExtractor.GetText(page));
                        if(text.Length > Limit) throw new InvalidDataException();
                    }
                break;
            case ".docx": case ".xlsx": case ".pptx":
                using(var archive = new ZipArchive(file)) {
                    long bytes = 0;
                    foreach(var part in archive.Entries) {
                        var n = part.FullName;
                        if(!n.EndsWith(".xml") || !(n is "word/document.xml" or "xl/sharedStrings.xml" ||
                            n.StartsWith("ppt/slides/slide") || n.StartsWith("xl/worksheets/sheet") ||
                            n.StartsWith("word/header") || n.StartsWith("word/footer"))) continue;
                        if((bytes += part.Length) > 32_000_000) throw new InvalidDataException();
                        token.ThrowIfCancellationRequested();
                        using var stream = part.Open();
                        using var xml = XmlReader.Create(stream, new XmlReaderSettings { MaxCharactersInDocument = 32_000_000, DtdProcessing = DtdProcessing.Prohibit });
                        while(xml.Read()) {
                            if(xml.NodeType == XmlNodeType.Text) text.Append(xml.Value);
                            if(xml.NodeType == XmlNodeType.EndElement && xml.LocalName is "p" or "si" or "c") text.Append(' ');
                            if(text.Length > Limit) throw new InvalidDataException();
                        }
                    }
                }
                break;
            default:
                if(file.Length > 4*Limit) throw new InvalidDataException();
                using(var reader = new StreamReader(file)) text.Append(reader.ReadToEnd());
                if(text.Length > Limit) throw new InvalidDataException();
                break;
        }
        return text.ToString().Replace('\r',' ').Replace('\n',' ');
    }

    public Results Run(string root, string query, CancellationToken token, string pattern = "*")
    {
        if(string.IsNullOrWhiteSpace(query) || !Directory.Exists(root)) throw new ArgumentException("Choose a folder and enter text.");
        var hits = new List<Hit>();
        int scanned = 0, skipped = 0;
        var watch = Stopwatch.StartNew();
        var folders = new Stack<string>();
        folders.Push(root);
        while(folders.TryPop(out var dir)) {
            try {
                foreach(var path in Directory.EnumerateFileSystemEntries(dir)) {
                    token.ThrowIfCancellationRequested();
                    if(watch.Elapsed.TotalSeconds > 90 || hits.Count >= 200) return new(hits,scanned,skipped,true);
                    try {
                        var info = new FileInfo(path);
                        var attributes = File.GetAttributes(path);
                        if((attributes & (FileAttributes.ReparsePoint | FileAttributes.Offline)) != 0) { skipped++; continue; }
                        if(attributes.HasFlag(FileAttributes.Directory)) {
                            if(info.Name is not (".git" or "node_modules" or "target")) folders.Push(path);
                            continue;
                        }
                        var type = info.Extension.ToLowerInvariant();
                        if(!Types.Contains(type) || !System.IO.Enumeration.FileSystemName.MatchesSimpleExpression(pattern, info.Name)) continue;
                        if(!cache.TryGetValue(path,out var data) || data.Size != info.Length || data.Changed != info.LastWriteTimeUtc) {
                            data = (info.Length,info.LastWriteTimeUtc,Read(path,type,token));
                            if(chars + data.Text.Length > 24_000_000 || cache.Count >= 12000) { cache.Clear(); chars=0; }
                            cache[path]=data;
                            chars+=data.Text.Length;
                        }
                        scanned++;
                        int offset = data.Text.IndexOf(query,StringComparison.OrdinalIgnoreCase);
                        if(offset < 0) continue;
                        int start = Math.Max(0,offset-50);
                        hits.Add(new(Path.GetRelativePath(root,path),data.Text.Substring(start,Math.Min(200,data.Text.Length-start)).Trim()));
                    } catch(Exception e) when(e is not (OperationCanceledException or OutOfMemoryException)) { skipped++; }
                }
            } catch(Exception e) when(e is IOException or UnauthorizedAccessException) { skipped++; }
        }
        return new(hits,scanned,skipped,false);
    }
}
