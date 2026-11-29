# Windows counterpart to spaceship_hud.sh. Read-only system telemetry.
param(
    [Parameter(Mandatory=$true)]
    [ValidateSet('nav','core','uplink')]
    [string]$Mode
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
# Generate Unicode glyphs explicitly so Windows PowerShell 5.1 does not
# depend on the source file encoding.
$tl = [char]0x250C
$bl = [char]0x2514
$horizontal = [char]0x2500
$degree = [char]0x00B0
$filledGlyph = [char]0x25B0
$emptyGlyph = [char]0x2591

function Panel([string]$Title, [string[]]$Rows) {
    [Console]::WriteLine("$tl$horizontal $Title")
    foreach ($row in $Rows) { [Console]::WriteLine("  $row") }
    [Console]::WriteLine("$bl" + ([string]$horizontal * 26))
}
function Warn-Metric([string]$Metric, $Failure) {
    [Console]::Error.WriteLine("$Metric unavailable: $Failure")
}
switch ($Mode) {
    'nav' {
        Panel '01 / NAVIGATION' @(
            'CRUISE         AUTO'
            "HDG         125.04$degree"
            ('UTC        ' + [DateTime]::UtcNow.ToString('HH:mm:ss'))
        )
    }
    'core' {
        $cpu = '--'; $gpu = '--'; $temp = '--'
        try {
            $sample = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'"
            if ($null -ne $sample) { $cpu = [math]::Min(100,[math]::Max(0,[int]$sample.PercentProcessorTime)) }
        } catch { Warn-Metric 'CPU' $_ }
        try {
            # Sum process utilization by physical GPU engine, then select
            # the busiest engine. Do not add unrelated engines together.
            $engines = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine
            $totals = @{}
            foreach ($engine in $engines) {
                $key = $engine.Name -replace '^pid_\d+_', ''
                if (!$totals.ContainsKey($key)) { $totals[$key] = 0 }
                $totals[$key] += [double]$engine.UtilizationPercentage
            }
            if ($totals.Count -gt 0) {
                $gpu = [int][math]::Min(100,[math]::Max(0,($totals.Values | Measure-Object -Maximum).Maximum))
            }
        } catch { Warn-Metric 'GPU' $_ }
        # Windows has no general unprivileged API for CPU package temperature.
        # ACPI thermal zones are not necessarily CPU sensors; leave '--'.
        Panel '02 / SYSTEMS' @(
            ('CPU            {0,3}%' -f $cpu)
            ('GPU            {0,3}%' -f $gpu)
            ('THERMAL       {0,3} C' -f $temp)
        )
    }
    'uplink' {
        $gain = '--'; $filled = 0; $status = 'NO SIGNAL'
        try {
            # IAudioEndpointVolume on the default multimedia playback device.
            # The helper exposes only read methods, not volume setters.
            Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class FloatpaperAudio {
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    class Enumerator {}
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IEnum {
        void EnumAudioEndpoints(int flow, uint mask, out IntPtr devices);
        void GetDefaultAudioEndpoint(int flow, int role, out IDevice device);
    }
    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDevice {
        void Activate(ref Guid iid, uint context, IntPtr parameters,
                      [MarshalAs(UnmanagedType.IUnknown)] out object result);
    }
    [ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IVolume {
        void RegisterControlChangeNotify(IntPtr p);
        void UnregisterControlChangeNotify(IntPtr p);
        void GetChannelCount(out uint count);
        void SetMasterVolumeLevel(float level, IntPtr context);
        void SetMasterVolumeLevelScalar(float level, IntPtr context);
        void GetMasterVolumeLevel(out float level);
        void GetMasterVolumeLevelScalar(out float level);
        void SetChannelVolumeLevel(uint channel, float level, IntPtr context);
        void SetChannelVolumeLevelScalar(uint channel, float level, IntPtr context);
        void GetChannelVolumeLevel(uint channel, out float level);
        void GetChannelVolumeLevelScalar(uint channel, out float level);
        void SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, IntPtr context);
        void GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
    }
    public static int[] Read() {
        IEnum enumerator = (IEnum)new Enumerator();
        IDevice device = null;
        object instance = null;
        try {
            enumerator.GetDefaultAudioEndpoint(0, 1, out device);
            Guid iid = typeof(IVolume).GUID;
            device.Activate(ref iid, 23, IntPtr.Zero, out instance);
            IVolume volume = (IVolume)instance;
            float level; bool muted;
            volume.GetMasterVolumeLevelScalar(out level);
            volume.GetMute(out muted);
            return new int[] { (int)Math.Round(level * 100), muted ? 1 : 0 };
        } finally {
            if (instance != null) Marshal.ReleaseComObject(instance);
            if (device != null) Marshal.ReleaseComObject(device);
            Marshal.ReleaseComObject(enumerator);
        }
    }
}
'@
            $reading = [FloatpaperAudio]::Read()
            $gain = $reading[0]
            $filled = [int][math]::Floor(($gain * 14 + 50) / 100)
            $filled = [math]::Min(14,[math]::Max(0,$filled))
            $status = 'ONLINE'
            if ($reading[1] -ne 0) { $status = 'MUTED'; $filled = 0 }
        } catch { Warn-Metric 'Audio endpoint' $_ }
        Panel '03 / AUDIO LINK' @(
            ('OUTPUT         {0,3}%' -f $gain)
            (([string]$filledGlyph * $filled) + ([string]$emptyGlyph * (14-$filled)))
            $status
        )
    }
}
