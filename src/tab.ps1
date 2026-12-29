# Resolve an Explorer tab by its shell browser window, never its caption.
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$items=@((New-Object -ComObject Shell.Application).Windows() | Where-Object {
 $_.FullName -like '*\explorer.exe' -and $_.HWND -eq [long]$env:RUSTARY_HWND
})
if($items.Count -gt 1){
 Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
[ComImport,Guid("6D5140C1-7436-11CE-8034-00AA006009FA"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface Services{[PreserveSig]int QueryService(ref Guid sid,ref Guid iid,[MarshalAs(UnmanagedType.Interface)]out Browser result);}
[ComImport,Guid("000214E2-0000-0000-C000-000000000046"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface Browser{[PreserveSig]int GetWindow(out IntPtr hwnd);}
public class Tab{
 [DllImport("user32.dll")] static extern IntPtr FindWindowExW(IntPtr parent,IntPtr after,[MarshalAs(UnmanagedType.LPWStr)]string cls,IntPtr title);
 public static bool Visible(object o){
 var sid=new Guid("4C96BE40-915C-11CF-99D3-00AA004AE837");
 var iid=typeof(Browser).GUID; Browser b; IntPtr h;
 return ((Services)o).QueryService(ref sid,ref iid,out b)==0 && b.GetWindow(out h)==0 && h==FindWindowExW(new IntPtr(long.Parse(Environment.GetEnvironmentVariable("RUSTARY_HWND"))),IntPtr.Zero,"ShellTabWindowClass",IntPtr.Zero);
 }
}
"@
 $items=@($items | Where-Object {[Tab]::Visible($_)})
}
if($items.Count -ne 1){exit 1}
if($env:RUSTARY_ACTION -eq 'go'){$items[0].Navigate2($env:RUSTARY_PATH)}
else{$items[0].Document.Folder.Self.Path}

