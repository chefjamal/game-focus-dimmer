using System.Diagnostics;

namespace GameFocusDimmer;

internal sealed class AppRuleDialog : Form
{
    private readonly ComboBox _actionCombo = new() { DropDownStyle = ComboBoxStyle.DropDownList };
    private readonly NumericUpDown _dimPercent = new() { Minimum = 10, Maximum = 95, Increment = 5 };
    private readonly CheckBox _useCustomDim = new() { Text = "Use custom dim % for this app", AutoSize = true };
    private readonly TextBox _notes = new() { Width = 320 };

    public AppRuleAction SelectedAction { get; private set; }
    public int? SelectedDimPercent { get; private set; }
    public string? Notes => string.IsNullOrWhiteSpace(_notes.Text) ? null : _notes.Text.Trim();

    public AppRuleDialog(string processName, string? windowTitle, AppRule existingRule, int defaultDimPercent, string mode)
    {
        Text = "App rule - Game Focus Dimmer";
        FormBorderStyle = FormBorderStyle.FixedDialog;
        StartPosition = FormStartPosition.CenterScreen;
        MinimizeBox = false;
        MaximizeBox = false;
        ShowInTaskbar = true;
        AutoSize = true;
        AutoSizeMode = AutoSizeMode.GrowAndShrink;
        Padding = new Padding(12);

        var layout = new TableLayoutPanel { Dock = DockStyle.Fill, AutoSize = true, ColumnCount = 2 };
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));

        var title = new Label
        {
            AutoSize = true,
            MaximumSize = new Size(520, 0),
            Text = $"Fullscreen app detected:\n{processName}" + (string.IsNullOrWhiteSpace(windowTitle) ? "" : $"\n\"{windowTitle}\"")
        };
        layout.Controls.Add(title, 0, 0);
        layout.SetColumnSpan(title, 2);

        var hint = new Label
        {
            AutoSize = true,
            MaximumSize = new Size(520, 0),
            ForeColor = SystemColors.GrayText,
            Text = mode == "allowlist"
                ? "Allowlist mode is active. Choose whether this app should trigger dimming."
                : "Blocklist mode is active. Choose whether this app should be dimmed or ignored."
        };
        layout.Controls.Add(hint, 0, 1);
        layout.SetColumnSpan(hint, 2);

        layout.Controls.Add(new Label { Text = "Action:", AutoSize = true, Anchor = AnchorStyles.Left, Padding = new Padding(0, 8, 0, 0) }, 0, 2);
        _actionCombo.Items.AddRange(new object[] { "Use default behavior", "Always dim this app", "Never dim this app" });
        _actionCombo.SelectedIndex = existingRule.Action switch
        {
            AppRuleAction.AlwaysDim => 1,
            AppRuleAction.NeverDim => 2,
            _ => 0
        };
        _actionCombo.Width = 260;
        layout.Controls.Add(_actionCombo, 1, 2);

        _useCustomDim.Checked = existingRule.DimPercent.HasValue;
        _dimPercent.Value = Math.Clamp(existingRule.DimPercent ?? defaultDimPercent, 10, 95);
        _dimPercent.Enabled = _useCustomDim.Checked;
        _useCustomDim.CheckedChanged += (_, _) => _dimPercent.Enabled = _useCustomDim.Checked;
        layout.Controls.Add(_useCustomDim, 0, 3);
        layout.SetColumnSpan(_useCustomDim, 2);
        layout.Controls.Add(new Label { Text = "Dim %:", AutoSize = true, Anchor = AnchorStyles.Left }, 0, 4);
        layout.Controls.Add(_dimPercent, 1, 4);

        layout.Controls.Add(new Label { Text = "Notes (optional):", AutoSize = true, Anchor = AnchorStyles.Left }, 0, 5);
        _notes.Text = existingRule.Notes ?? string.Empty;
        layout.Controls.Add(_notes, 1, 5);

        var buttons = new FlowLayoutPanel { FlowDirection = FlowDirection.RightToLeft, AutoSize = true, Dock = DockStyle.Fill };
        var ok = new Button { Text = "Save", DialogResult = DialogResult.OK, AutoSize = true };
        var cancel = new Button { Text = "Cancel", DialogResult = DialogResult.Cancel, AutoSize = true };
        var open = new Button { Text = "Open file location", AutoSize = true };
        open.Click += (_, _) => TryOpenProcessLocation(processName);
        buttons.Controls.Add(ok);
        buttons.Controls.Add(cancel);
        buttons.Controls.Add(open);
        layout.Controls.Add(buttons, 0, 6);
        layout.SetColumnSpan(buttons, 2);

        AcceptButton = ok;
        CancelButton = cancel;
        Controls.Add(layout);
    }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        if (DialogResult == DialogResult.OK)
        {
            SelectedAction = _actionCombo.SelectedIndex switch
            {
                1 => AppRuleAction.AlwaysDim,
                2 => AppRuleAction.NeverDim,
                _ => AppRuleAction.Default
            };
            SelectedDimPercent = _useCustomDim.Checked ? (int)_dimPercent.Value : null;
        }
        base.OnFormClosing(e);
    }

    private static void TryOpenProcessLocation(string processName)
    {
        try
        {
            var proc = Process.GetProcessesByName(processName).FirstOrDefault();
            var path = proc?.MainModule?.FileName;
            if (!string.IsNullOrWhiteSpace(path))
                Process.Start(new ProcessStartInfo { FileName = "explorer.exe", Arguments = $"/select,\"{path}\"", UseShellExecute = true });
            else
                MessageBox.Show("Couldn't locate the running process file.", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Information);
        }
        catch
        {
            MessageBox.Show("Couldn't open the process location.", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Information);
        }
    }
}
