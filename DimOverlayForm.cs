namespace GameFocusDimmer;

internal sealed class DimOverlayForm : Form
{
    public Screen TargetScreen { get; }

    public DimOverlayForm(Screen screen, int dimPercent)
    {
        TargetScreen = screen;
        StartPosition = FormStartPosition.Manual;
        Bounds = screen.Bounds;
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        BackColor = Color.Black;
        Opacity = Math.Clamp(dimPercent, 0, 90) / 100.0;
        DoubleBuffered = true;
    }

    public void SetDimPercent(int dimPercent)
    {
        Opacity = Math.Clamp(dimPercent, 0, 90) / 100.0;
    }

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= NativeMethods.WS_EX_TOOLWINDOW
                        | NativeMethods.WS_EX_TRANSPARENT
                        | NativeMethods.WS_EX_NOACTIVATE;
            return cp;
        }
    }

    protected override bool ShowWithoutActivation => true;
}
