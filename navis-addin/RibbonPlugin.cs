using System;
using Autodesk.Navisworks.Api.Plugins;

namespace ManageBIM.Navis
{
    /// <summary>
    /// The "ManageBIM" ribbon tab in Navisworks (0.30.15), in place of the buttons under
    /// Tool add-ins: Send | Coordinate | Live Link | ManageBIM. The layout is in
    /// en-US\ManageBIM.xaml and the icons (mb_*_16 / _32.png) next to this DLL; every command
    /// runs the existing plugin, inside its error guard (Safe.Plugin), so a failure never
    /// closes Navisworks.
    /// </summary>
    [Plugin("ManageBIMRibbon", "MBIM", DisplayName = "ManageBIM")]
    [RibbonLayout("ManageBIM.xaml")]
    [RibbonTab("ID_MB_Tab", DisplayName = "ManageBIM")]
    [Command("ID_MB_Send", DisplayName = "Send to\nManageBIM", Icon = "mb_send_16.png", LargeIcon = "mb_send_32.png",
        ToolTip = "Send the open model straight into ManageBIM", ExtendedToolTip = "Opens ManageBIM if needed. Send again to update the model live - the selection, hidden items and camera are kept.")]
    [Command("ID_MB_SendSel", DisplayName = "Send\nselection", Icon = "mb_sendsel_16.png", LargeIcon = "mb_sendsel_32.png",
        ToolTip = "Send only the selected elements into ManageBIM",
        ExtendedToolTip = "Select what you need (a level, a discipline, an area) in the Selection Tree or in the 3D view, then press this: only those elements are sent, with their geometry, colours and properties. Ideal for very large models.")]
    [Command("ID_MB_Export", DisplayName = "Export BIMC", Icon = "mb_export_16.png", LargeIcon = "mb_export_32.png",
        ToolTip = "Save the model as a ManageBIM .bimc file (geometry, colours, all properties)")]
    [Command("ID_MB_Issues", DisplayName = "Issues", Icon = "mb_issues_16.png", LargeIcon = "mb_issues_32.png",
        ToolTip = "Bring the ManageBIM issues / viewpoints in as Saved Viewpoints (camera, section box, comments)")]
    [Command("ID_MB_IssuesBack", DisplayName = "Return\nissues", Icon = "mb_issuesback_16.png", LargeIcon = "mb_issuesback_32.png",
        ToolTip = "Send the status and the comments of the ManageBIM issues back to ManageBIM",
        ExtendedToolTip = "Change the status of an issue's Saved Viewpoint (or add a comment), then press this: ManageBIM updates the issue. When the model is sent again with the element fixed, ManageBIM closes the issue by itself.")]
    [Command("ID_MB_Coordination", DisplayName = "Coordination", Icon = "mb_coordination_16.png", LargeIcon = "mb_coordination_32.png",
        ToolTip = "Show the clearance zones, voids and placeholders sent from ManageBIM (display only)")]
    [Command("ID_MB_Levels", DisplayName = "Levels", Icon = "mb_levels_16.png", LargeIcon = "mb_levels_32.png",
        ToolTip = "Levels from ManageBIM as selection sets and plan viewpoints")]
    [Command("ID_MB_Walk", DisplayName = "Walk path", Icon = "mb_walk_16.png", LargeIcon = "mb_walk_32.png",
        ToolTip = "Turn the walk path drawn in ManageBIM into a viewpoint animation")]
    [Command("ID_MB_LiveLink", DisplayName = "Live\nLink", Icon = "mb_livelink_16.png", LargeIcon = "mb_livelink_32.png", CanToggle = true,
        ToolTip = "Live Link: the selection follows ManageBIM and Revit, both ways (click again to stop)",
        ExtendedToolTip = "Elements are matched by IFC GUID / Revit UniqueId. In ManageBIM turn it on in Select > Live Link > Sync Selection.")]
    [Command("ID_MB_LiveZoom", DisplayName = "Zoom to\nselection", Icon = "mb_zoom_16.png", LargeIcon = "mb_zoom_32.png", CanToggle = true,
        ToolTip = "Live Link: zoom the view to the elements selected in ManageBIM / Revit")]
    [Command("ID_MB_Hub", DisplayName = "ManageBIM", Icon = "mb_hub_16.png", LargeIcon = "mb_hub_32.png",
        ToolTip = "All ManageBIM commands in one window, each with a short description")]
    public class RibbonPlugin : CommandHandlerPlugin
    {
        public override int ExecuteCommand(string name, params string[] parameters) => Safe.Plugin("Ribbon " + name, parameters, () =>
        {
            switch (name)
            {
                case "ID_MB_Send": return new SendPlugin().Execute(parameters);
                case "ID_MB_SendSel": return new SendSelectionPlugin().Execute(parameters);
                case "ID_MB_Export": return new ExportPlugin().Execute(parameters);
                case "ID_MB_Issues": return new IssuesPlugin().Execute(parameters);
                case "ID_MB_IssuesBack": return new ReturnIssuesPlugin().Execute(parameters);
                case "ID_MB_Coordination": return new CoordinationPlugin().Execute(parameters);
                case "ID_MB_Levels": return new LevelsPlugin().Execute(parameters);
                case "ID_MB_Walk": return new WalkPlugin().Execute(parameters);
                // the toggles show their state on the ribbon: no message box needed
                case "ID_MB_LiveLink": NavisSync.Toggle(); return 0;
                case "ID_MB_LiveZoom": NavisSync.ZoomOnSync = !NavisSync.ZoomOnSync; return 0;
                case "ID_MB_Hub": return new HubPlugin().Execute(parameters);
                default: return 0;
            }
        });

        public override CommandState CanExecuteCommand(string name)
        {
            var s = new CommandState(true);
            // Send selection is available only while something is selected
            if (name == "ID_MB_SendSel")
            {
                var d = Autodesk.Navisworks.Api.Application.ActiveDocument;
                s.IsEnabled = d != null && d.CurrentSelection.SelectedItems.Count > 0;
            }
            if (name == "ID_MB_LiveLink") s.IsChecked = NavisSync.IsOn;
            if (name == "ID_MB_LiveZoom") s.IsChecked = NavisSync.ZoomOnSync;
            return s;
        }

        public override bool TryShowCommandHelp(string name) => false;
    }
}
