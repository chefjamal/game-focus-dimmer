using System.ComponentModel;

namespace GameFocusDimmer;

internal sealed class SettingsForm : Form
{
    private readonly AppSettings _settings;
    private readonly Action _onSaved;

    private readonly CheckBox _enabled = new() { Text = "Enabled", AutoSize = true };
    private readonly CheckBox _startWithWindows = new() { Text = "Start with Windows", AutoSize = true };
    private readonly ComboBox _mode = new() { DropDownStyle = ComboBoxStyle.DropDownList };
    private readonly NumericUpDown _dim = new() { Minimum = 10, Maximum = 95, Increment = 5, Width = 80 };
    private readonly NumericUpDown _coverage = new() { Minimum = 85, Maximum = 100, Increment = 1, Width = 80 };
    private readonly NumericUpDown _delay = new() { Minimum = 0, Maximum = 10000, Increment = 100, Width = 100 };
    private readonly NumericUpDown _fade = new() { Minimum = 0, Maximum = 3000, Increment = 50, Width = 100 };
    private readonly NumericUpDown _poll = new() { Minimum = 200, Maximum = 2000, Increment = 100, Width = 100 };
    private readonly CheckBox _hotkeyEnabled = new() { Text = "Enable toggle hotkey", AutoSize = true };
    private readonly TextBox _hotkey = new() { Width = 160 };
    private readonly CheckBox _prompt = new() { Text = "Prompt on first unknown fullscreen app", AutoSize = true };
    private readonly CheckBox _notifications = new() { Text = "Show notifications", AutoSize = true };
    private readonly CheckBox _pauseAutoPauseApps = new() { Text = "Pause when recording/streaming app is running", AutoSize = true };
    private readonly TextBox _autoPauseApps = new() { Width = 320 };
    private readonly DataGridView _rules = new() { Dock = DockStyle.Fill, AutoGenerateColumns = false, AllowUserToAddRows = false, AllowUserToDeleteRows = true };
    private readonly DataGridView _monitors = new() { Dock = DockStyle.Fill, AutoGenerateColumns = false, AllowUserToAddRows = false, AllowUserToDeleteRows = false };
    private readonly TextBox _blocklist = new() { Multiline = true, ScrollBars = ScrollBars.Vertical, Height = 100, Width = 320 };
    private readonly TextBox _allowlist = new() { Multiline = true, ScrollBars = ScrollBars.Vertical, Height = 100, Width = 320 };

    public SettingsForm(AppSettings settings, Action onSaved)
    {
        _settings = settings;
        _onSaved = onSaved;
        Text = "Settings - Game Focus Dimmer";
        StartPosition = FormStartPosition.CenterScreen;
        MinimumSize = new Size(720, 640);
        Size = new Size(820, 760);

        _mode.Items.AddRange(new object[] { "blocklist", "allowlist" });
        _mode.SelectedItem = _settings.Mode;
        _enabled.Checked = _settings.Enabled;
        _startWithWindows.Checked = StartupManager.IsEnabled();
        _dim.Value = Math.Clamp(_settings.DimPercent, 10, 95);
        _coverage.Value = Math.Clamp(_settings.FullscreenCoveragePercent, 85, 100);
        _delay.Value = Math.Clamp(_settings.TriggerDelayMs, 0, 10000);
        _fade.Value = Math.Clamp(_settings.FadeDurationMs, 0, 3000);
        _poll.Value = Math.Clamp(_settings.PollIntervalMs, 200, 2000);
        _hotkeyEnabled.Checked = _settings.HotkeyEnabled;
        _hotkey.Text = _settings.Hotkey;
        _prompt.Checked = _settings.PromptForUnknownApps;
        _notifications.Checked = _settings.ShowNotifications;
        _pauseAutoPauseApps.Checked = _settings.PauseWhenAutoPauseAppsRunning;
        _autoPauseApps.Text = string.Join(Environment.NewLine, _settings.AutoPauseProcesses);
        _blocklist.Text = string.Join(Environment.NewLine, _settings.Blocklist);
        _allowlist.Text = string.Join(Environment.NewLine, _settings.Allowlist);

        var tabs = new TabControl { Dock = DockStyle.Fill };
        tabs.TabPages.Add(BuildGeneralTab());
        tabs.TabPages.Add(BuildRulesTab());
        tabs.TabPages.Add(BuildMonitorsTab());
        tabs.TabPages.Add(BuildAdvancedTab());

        var buttons = new FlowLayoutPanel { Dock = DockStyle.Bottom, FlowDirection = FlowDirection.RightToLeft, Height = 48, Padding = new Padding(8) };
        var save = new Button { Text = "Save", AutoSize = true, DialogResult = DialogResult.OK };
        var cancel = new Button { Text = "Cancel", AutoSize = true, DialogResult = DialogResult.Cancel };
        save.Click += Save;
        buttons.Controls.Add(save);
        buttons.Controls.Add(cancel);

        Controls.Add(tabs);
        Controls.Add(buttons);
        AcceptButton = save;
        CancelButton = cancel;
    }

    private TabPage BuildGeneralTab()
    {
        var page = new TabPage("General");
        var layout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 11, Padding = new Padding(12) };
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        for (int i = 0; i < layout.RowCount; i++) layout.RowStyles.Add(new RowStyle(SizeType.AutoSize));

        AddRow(layout, 0, _enabled);
        AddRow(layout, 1, _startWithWindows);
        AddLabeled(layout, 2, "Mode:", _mode);
        AddLabeled(layout, 3, "Default dim %:", _dim);
        AddLabeled(layout, 4, "Fullscreen coverage %:", _coverage);
        AddLabeled(layout, 5, "Trigger delay (ms):", _delay);
        AddLabeled(layout, 6, "Fade duration (ms):", _fade);
        AddLabeled(layout, 7, "Poll interval (ms):", _poll);
        AddRow(layout, 8, _hotkeyEnabled);
        AddLabeled(layout, 9, "Hotkey:", _hotkey);
        var hint = new Label { AutoSize = true, ForeColor = SystemColors.GrayText, Text = "Example: Ctrl+Alt+D, Ctrl+Shift+F8, Win+Alt+D" };
        AddRow(layout, 10, hint);
        page.Controls.Add(layout);
        return page;
    }

    private TabPage BuildRulesTab()
    {
        var page = new TabPage("App rules");
        var split = new SplitContainer { Dock = DockStyle.Fill, Orientation = Orientation.Horizontal };
        split.Panel1MinSize = 160;
        split.Panel2MinSize = 160;

        _rules.Columns.Add(new DataGridViewCheckBoxColumn { Name = "AlwaysDim", HeaderText = "Always dim", Width = 90 });
        _rules.Columns.Add(new DataGridViewCheckBoxColumn { Name = "NeverDim", HeaderText = "Never dim", Width = 90 });
        _rules.Columns.Add(new DataGridViewTextBoxColumn { DataPropertyName = "ProcessName", HeaderText = "Process", Width = 180, ReadOnly = true });
        _rules.Columns.Add(new DataGridViewTextBoxColumn { DataPropertyName = "DimPercent", HeaderText = "Dim %", Width = 70 });
        _rules.Columns.Add(new DataGridViewTextBoxColumn { DataPropertyName = "Notes", HeaderText = "Notes", AutoSizeMode = DataGridViewAutoSizeColumnMode.Fill });
        _rules.DataSource = new BindingList<AppRule>(_settings.AppRules.Select(CloneRule).ToList());
        _rules.CellValidated += RulesCellValidated;

        var help = new Label
        {
            Dock = DockStyle.Top,
            AutoSize = true,
            Padding = new Padding(6),
            ForeColor = SystemColors.GrayText,
            Text = "Per-app rules override the global mode. Set Dim % to override the default dim level."
        };

        split.Panel1.Controls.Add(_rules);
        split.Panel2.Controls.Add(help);

        var lists = new TableLayoutPanel { Dock = DockStyle.Bottom, Height = 180, ColumnCount = 2, Padding = new Padding(6) };
        lists.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
        lists.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
        lists.Controls.Add(new Label { Text = "Blocklist (one process per line)", AutoSize = true }, 0, 0);
        lists.Controls.Add(_blocklist, 0, 1);
        lists.Controls.Add(new Label { Text = "Allowlist (one process per line)", AutoSize = true }, 1, 0);
        lists.Controls.Add(_allowlist, 1, 1);
        split.Panel2.Controls.Add(lists);

        page.Controls.Add(split);
        return page;
    }

    private TabPage BuildMonitorsTab()
    {
        var page = new TabPage("Monitors");
        var rules = Screen.AllScreens.Where(s => !s.Primary).Select(s =>
        {
            var existing = _settings.FindMonitorRule(s.DeviceName);
            return new MonitorRule
            {
                DeviceName = s.DeviceName,
                Enabled = existing?.Enabled ?? true,
                DimPercent = existing?.DimPercent
            };
        }).ToList();

        _monitors.Columns.Add(new DataGridViewCheckBoxColumn { DataPropertyName = "Enabled", HeaderText = "Dim this monitor", Width = 130 });
        _monitors.Columns.Add(new DataGridViewTextBoxColumn { DataPropertyName = "DeviceName", HeaderText = "Display", Width = 220, ReadOnly = true });
        _monitors.Columns.Add(new DataGridViewTextBoxColumn { DataPropertyName = "DimPercent", HeaderText = "Dim % (blank=global)", AutoSizeMode = DataGridViewAutoSizeColumnMode.Fill });
        _monitors.DataSource = new BindingList<MonitorRule>(rules);

        var help = new Label
        {
            Dock = DockStyle.Top,
            AutoSize = true,
            Padding = new Padding(8),
            ForeColor = SystemColors.GrayText,
            Text = "Only non-primary monitors can be dimmed. Leave Dim % blank to use the global or per-app value."
        };
        page.Controls.Add(_monitors);
        page.Controls.Add(help);
        return page;
    }

    private TabPage BuildAdvancedTab()
    {
        var page = new TabPage("Advanced");
        var layout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 5, Padding = new Padding(12) };
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        for (int i = 0; i < layout.RowCount; i++) layout.RowStyles.Add(new RowStyle(SizeType.AutoSize));

        AddRow(layout, 0, _prompt);
        AddRow(layout, 1, _notifications);
        AddRow(layout, 2, _pauseAutoPauseApps);
        AddLabeled(layout, 3, "Auto-pause processes:", _autoPauseApps);
        var hint = new Label { AutoSize = true, ForeColor = SystemColors.GrayText, Text = "One process name per line (for example obs64). While these run, dimming is paused." };
        AddRow(layout, 4, hint);
        page.Controls.Add(layout);
        return page;
    }

    private static void AddRow(TableLayoutPanel layout, int row, Control control)
    {
        layout.Controls.Add(control, 0, row);
        layout.SetColumnSpan(control, 2);
    }

    private static void AddLabeled(TableLayoutPanel layout, int row, string label, Control control)
    {
        layout.Controls.Add(new Label { Text = label, AutoSize = true, Anchor = AnchorStyles.Left, Padding = new Padding(0, 6, 0, 0) }, 0, row);
        layout.Controls.Add(control, 1, row);
    }

    private void RulesCellValidated(object? sender, DataGridViewCellEventArgs e)
    {
        if (e.RowIndex < 0 || e.RowIndex >= _rules.Rows.Count || _rules.Rows[e.RowIndex].DataBoundItem is not AppRule rule) return;
        if (e.ColumnIndex < 0 || e.ColumnIndex >= _rules.Columns.Count) return;
        var name = _rules.Columns[e.ColumnIndex].Name;
        if (name == "AlwaysDim" && Convert.ToBoolean(_rules.Rows[e.RowIndex].Cells[e.ColumnIndex].Value)) rule.Action = AppRuleAction.AlwaysDim;
        if (name == "NeverDim" && Convert.ToBoolean(_rules.Rows[e.RowIndex].Cells[e.ColumnIndex].Value)) rule.Action = AppRuleAction.NeverDim;
    }

    private void Save(object? sender, EventArgs e)
    {
        if (!HotkeySetting.TryParse(_hotkey.Text, out var hotkey, out var error))
        {
            MessageBox.Show($"Invalid hotkey: {error}", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Error);
            DialogResult = DialogResult.None;
            return;
        }

        _settings.Enabled = _enabled.Checked;
        _settings.Mode = _mode.SelectedItem?.ToString() ?? "blocklist";
        _settings.DimPercent = (int)_dim.Value;
        _settings.FullscreenCoveragePercent = (int)_coverage.Value;
        _settings.TriggerDelayMs = (int)_delay.Value;
        _settings.FadeDurationMs = (int)_fade.Value;
        _settings.PollIntervalMs = (int)_poll.Value;
        _settings.HotkeyEnabled = _hotkeyEnabled.Checked;
        _settings.Hotkey = hotkey!.Display;
        _settings.PromptForUnknownApps = _prompt.Checked;
        _settings.ShowNotifications = _notifications.Checked;
        _settings.PauseWhenAutoPauseAppsRunning = _pauseAutoPauseApps.Checked;
        _settings.AutoPauseProcesses = SplitLines(_autoPauseApps.Text);
        _settings.Blocklist = SplitLines(_blocklist.Text);
        _settings.Allowlist = SplitLines(_allowlist.Text);
        _settings.AppRules = (_rules.DataSource as BindingList<AppRule>)?.Select(CloneRule).ToList() ?? new List<AppRule>();
        _settings.MonitorRules = (_monitors.DataSource as BindingList<MonitorRule>)?.Select(CloneMonitor).ToList() ?? new List<MonitorRule>();
        _settings.Normalize();
        _settings.Save();

        try
        {
            StartupManager.SetEnabled(_startWithWindows.Checked);
        }
        catch (Exception ex)
        {
            MessageBox.Show($"Saved settings, but could not update Start with Windows: {ex.Message}", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }

        _onSaved();
    }

    private static List<string> SplitLines(string text) => text.Split(new[] { '\r', '\n' }, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries).ToList();

    private static AppRule CloneRule(AppRule r) => new()
    {
        ProcessName = r.ProcessName,
        Action = r.Action,
        DimPercent = r.DimPercent,
        Notes = r.Notes
    };

    private static MonitorRule CloneMonitor(MonitorRule r) => new()
    {
        DeviceName = r.DeviceName,
        Enabled = r.Enabled,
        DimPercent = r.DimPercent
    };
}
