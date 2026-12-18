namespace GameFocusDimmer;

internal sealed class HotkeyWindow : NativeWindow, IDisposable
{
    private readonly Action _onHotkey;
    private readonly int _id;
    private static int _nextId = 9000;

    public HotkeyWindow(Action onHotkey)
    {
        _onHotkey = onHotkey;
        _id = System.Threading.Interlocked.Increment(ref _nextId);
        var cp = new CreateParams();
        CreateHandle(cp);
    }

    public bool Register(HotkeySetting hotkey, out string error)
    {
        error = string.Empty;
        Unregister();
        if (!NativeMethods.RegisterHotKey(Handle, _id, hotkey.Modifiers | NativeMethods.MOD_NOREPEAT, hotkey.Key))
        {
            error = "Windows rejected the hotkey (it may be in use by another app).";
            return false;
        }
        return true;
    }

    public void Unregister()
    {
        try { NativeMethods.UnregisterHotKey(Handle, _id); } catch { }
    }

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == NativeMethods.WM_HOTKEY && m.WParam.ToInt32() == _id)
        {
            try { _onHotkey(); } catch { }
        }
        base.WndProc(ref m);
    }

    public void Dispose()
    {
        Unregister();
        if (Handle != IntPtr.Zero) DestroyHandle();
    }
}
