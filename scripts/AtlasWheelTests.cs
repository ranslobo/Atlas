using System.Reflection;
using Avalonia;
using Avalonia.Headless;
using Avalonia.Headless.XUnit;
using Avalonia.Threading;
using Filee.App.Services;
using Filee.App.ViewModels;
using Filee.Core.Settings;

namespace Filee.App.Tests;

public class AtlasWheelTests
{
    [AvaloniaFact]
    public async Task AtlasLaunchReplacesPreviousSelection()
    {
        TestServices.EnsureInitialized("en");
        var settings = AppHost.Get<UserDataStore>().Settings;
        var original = (settings.ContextMenuEnabled, settings.Theme.ReduceMotion);
        settings.ContextMenuEnabled = false;
        settings.Theme.ReduceMotion = true;
        AppHost.Get<ThemeService>().Apply(settings.Theme, "en");
        var radial = AppHost.Get<RadialController>();
        var vm = AppHost.Get<RadialViewModel>();
        var app = (App)Application.Current!;
        var method = typeof(App).GetMethod("HandleCommandLine", BindingFlags.NonPublic | BindingFlags.Instance)!;
        async Task Launch(params string[] files)
        {
            Directory.CreateDirectory(TestServices.DataDirectory);
            foreach (var path in files) File.WriteAllBytes(path, []);
            method.Invoke(app, [CommandLine.Parse(["--convert", .. files]), false, true]);
            await Task.Delay(550);
            Dispatcher.UIThread.RunJobs();
            Assert.True(radial.IsVisible);
            using var frame = radial.Window!.CaptureRenderedFrame();
            frame?.Save(Path.Combine(TestServices.ScreenshotDirectory, Path.GetFileName(files[0])+".png"));
            Assert.Equal(files, vm.Files);
            Assert.Equal(vm.Presets.Select(p => p.Id), radial.Window.DonutControl.Items!.Select(i => i.Id));
        }
        string Sample(string name) => Path.Combine(TestServices.DataDirectory, name);
        try
        {
            await Launch(Sample("photo.png"));
            Assert.Contains(vm.Presets, p => p.Id == "to-jpg");
            await Launch(Sample("movie.mp4"));
            Assert.Contains(vm.Presets, p => p.Id == "to-mov");
            radial.Close(animate: false);
            Dispatcher.UIThread.RunJobs();
            await Task.Delay(100);
            await Launch(Sample("track.wav"), Sample("song.mp3"));
            Assert.Contains(vm.Presets, p => p.Id == "to-m4a");
            await Launch(Sample("doc.pdf"));
            Assert.Contains(vm.Presets, p => p.Id == "to-docx");
            await Launch(Sample("doc.txt"));
            Assert.Contains(vm.Presets, p => p.Id == "to-html");
        }
        finally
        {
            radial.Close(animate: false);
            (settings.ContextMenuEnabled, settings.Theme.ReduceMotion) = original;
            AppHost.Get<ThemeService>().Apply(settings.Theme, "en");
        }
    }
}
