using System;
using System.Collections.Generic;
using System.Globalization;
using WinForms = System.Windows.Forms;
using Autodesk.Revit.Attributes;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;

namespace ManageBIM.Revit
{
    /// <summary>
    /// "Return all issues": one status and one optional comment sent back to ManageBIM for every issue at once
    /// (the coordination meeting: everything reviewed, then all of them In progress / Resolved).
    /// </summary>
    [Transaction(TransactionMode.Manual)]
    [Regeneration(RegenerationOption.Manual)]
    public class ReturnIssuesCommand : IExternalCommand
    {
        public Result Execute(ExternalCommandData commandData, ref string message, ElementSet elements)
        {
            string msg = message;
            Result r = Safe.Command(GetType().Name.Replace("Command", ""), () => Run(ref msg), out string error);
            message = error ?? msg;
            return r;
        }

        private Result Run(ref string message)
        {
            var issues = ManageBimIssues.Read(out string err);
            if (issues.Count == 0) { TaskDialog.Show("ManageBIM", err); return Result.Cancelled; }

            string status, comment;
            if (!Ask(issues.Count, out status, out comment)) return Result.Cancelled;
            if (string.IsNullOrEmpty(status) && string.IsNullOrEmpty(comment))
            {
                message = "Nothing to send.";
                return Result.Cancelled;
            }

            var updates = new List<string[]>();
            foreach (var it in issues)
            {
                if (string.IsNullOrEmpty(it.Guid)) continue;
                updates.Add(new[] { it.Guid, status ?? "", Environment.UserName, DateTime.Now.ToString("yyyy-MM-ddTHH:mm:ss", CultureInfo.InvariantCulture), comment ?? "" });
            }
            int n = IssueReturn.Write("Revit", updates);
            TaskDialog.Show("ManageBIM", n > 0
                ? $"Sent {n} issue update(s) to ManageBIM: {(string.IsNullOrEmpty(status) ? "status unchanged" : status)}{(string.IsNullOrEmpty(comment) ? "" : " and one comment")}."
                : "No issue has a GUID to send.");
            return n > 0 ? Result.Succeeded : Result.Failed;
        }

        /// <summary>Status ("" = unchanged) and comment for every issue.</summary>
        private static bool Ask(int count, out string status, out string comment)
        {
            status = "";
            comment = "";
            using (var form = new WinForms.Form { Text = "ManageBIM - return all issues", Width = 560, Height = 330, StartPosition = WinForms.FormStartPosition.CenterScreen, MinimizeBox = false, MaximizeBox = false, ShowInTaskbar = false })
            {
                var info = new WinForms.Label { Dock = WinForms.DockStyle.Top, Height = 48, Padding = new WinForms.Padding(8, 8, 8, 0), Text = $"The status and the comment are sent to ManageBIM for all {count} issues (the comments typed in ManageBIM are kept):" };
                var combo = new WinForms.ComboBox { Dock = WinForms.DockStyle.Top, DropDownStyle = WinForms.ComboBoxStyle.DropDownList };
                combo.Items.AddRange(new object[] { "Leave the status unchanged", "In Progress", "Resolved", "Closed" });
                combo.SelectedIndex = 0;
                var box = new WinForms.TextBox { Dock = WinForms.DockStyle.Fill, Multiline = true, ScrollBars = WinForms.ScrollBars.Vertical, AcceptsReturn = true };
                var bar = new WinForms.FlowLayoutPanel { Dock = WinForms.DockStyle.Bottom, Height = 40, FlowDirection = WinForms.FlowDirection.RightToLeft, Padding = new WinForms.Padding(6) };
                var ok = new WinForms.Button { Text = "Send", DialogResult = WinForms.DialogResult.OK, Width = 100 };
                var cancel = new WinForms.Button { Text = "Cancel", DialogResult = WinForms.DialogResult.Cancel, Width = 80 };
                bar.Controls.Add(ok);
                bar.Controls.Add(cancel);
                form.Controls.Add(box);
                form.Controls.Add(bar);
                form.Controls.Add(combo);
                form.Controls.Add(info);
                form.AcceptButton = ok;
                form.CancelButton = cancel;
                if (form.ShowDialog() != WinForms.DialogResult.OK) return false;
                status = combo.SelectedIndex == 1 ? "In Progress" : combo.SelectedIndex == 2 ? "Resolved" : combo.SelectedIndex == 3 ? "Closed" : "";
                comment = box.Text.Trim();
                return true;
            }
        }
    }
}

