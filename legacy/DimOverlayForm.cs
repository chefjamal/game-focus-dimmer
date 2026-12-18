namespace GameFocusDimmer;

internal sealed class DimOverlayForm : Form
{
    public Screen TargetScreen { get; }
    private readonly System.Windows.Forms.Timer _fadeTimer;
    private double _targetOpacity;
    private double _fadeStep;
    private Action? _onFadeComplete;

    public DimOverlayForm(Screen screen, int dimPercent)
    {
        TargetScreen = screen;
        StartPosition = FormStartPosition.Manual;
        Bounds = screen.Bounds;
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        BackColor = Color.Black;
        Opacity = 0;
        DoubleBuffered = true;
        _targetOpacity = DimPercentToOpacity(dimPercent);
        _fadeTimer = new System.Windows.Forms.Timer { Interval = 16 };
        _fadeTimer.Tick += (_, _) => FadeTick();
    }

    public void SetDimPercent(int dimPercent)
    {
        _targetOpacity = DimPercentToOpacity(dimPercent);
        if (!_fadeTimer.Enabled)
            Opacity = _targetOpacity;
    }

    public void FadeTo(int dimPercent, int durationMs, Action? onComplete = null)
    {
        _onFadeComplete = onComplete;
        _targetOpacity = DimPercentToOpacity(dimPercent);
        if (durationMs <= 0)
        {
            Opacity = _targetOpacity;
            CompleteFade();
            return;
        }

        var delta = _targetOpacity - Opacity;
        if (Math.Abs(delta) < 0.01)
        {
            Opacity = _targetOpacity;
            CompleteFade();
            return;
        }

        int steps = Math.Max(1, durationMs / Math.Max(1, _fadeTimer.Interval));
        _fadeStep = delta / steps;
        _fadeTimer.Start();
    }

    public void FadeOut(int durationMs, Action? onComplete = null)
    {
        _onFadeComplete = onComplete;
        _targetOpacity = 0;
        if (durationMs <= 0 || Opacity <= 0.01)
        {
            Opacity = 0;
            CompleteFade();
            return;
        }
        int steps = Math.Max(1, durationMs / Math.Max(1, _fadeTimer.Interval));
        _fadeStep = -Opacity / steps;
        _fadeTimer.Start();
    }

    private void FadeTick()
    {
        var next = Opacity + _fadeStep;
        bool done = (_fadeStep >= 0 && next >= _targetOpacity) || (_fadeStep < 0 && next <= _targetOpacity);
        if (done)
        {
            Opacity = Math.Clamp(_targetOpacity, 0, 1);
            CompleteFade();
            return;
        }

        Opacity = Math.Clamp(next, 0, 1);
    }

    private void CompleteFade()
    {
        _fadeTimer.Stop();
        var cb = _onFadeComplete;
        _onFadeComplete = null;
        cb?.Invoke();
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _fadeTimer.Dispose();
        }
        base.Dispose(disposing);
    }

    private static double DimPercentToOpacity(int dimPercent)
        => Math.Clamp(dimPercent, 0, 95) / 100.0;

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
