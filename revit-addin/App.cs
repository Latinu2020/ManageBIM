using System;
using System.IO;
using System.Reflection;
using System.Windows.Media.Imaging;
using Autodesk.Revit.UI;

namespace ManageBIM.Revit
{
    /// <summary>
    /// The "ManageBIM" tab (0.30.14): Send ▾ (send / send selection / export), Coordinate ▾
    /// (issues / coordination objects / reference), Live Link, and ManageBIM (all commands).
    /// </summary>
    public class App : IExternalApplication
    {
        public Result OnStartup(UIControlledApplication app)
        {
            const string tab = "ManageBIM";
            try { app.CreateRibbonTab(tab); } catch { /* tab already exists */ }
            RibbonPanel panel = app.CreateRibbonPanel(tab, "ManageBIM");
            string asm = Assembly.GetExecutingAssembly().Location;
            string dir = Path.GetDirectoryName(asm);
            // the installer puts the icons next to the DLL; a development build keeps them in Resources\
            var large = LoadImage(Path.Combine(dir, "managebim32.png")) ?? LoadImage(Path.Combine(dir, "Resources", "managebim32.png"));
            var small = LoadImage(Path.Combine(dir, "managebim16.png")) ?? LoadImage(Path.Combine(dir, "Resources", "managebim16.png"));

            PushButtonData B(string id, string text, Type cmd, string tip, string desc) =>
                new PushButtonData(id, text, asm, cmd.FullName) { ToolTip = tip, LongDescription = desc, LargeImage = large, Image = small };

            // 0.30.14: four large controls instead of eight - related commands are grouped
            // under a split button (Send) and a pulldown (Coordinate); the button ids are unchanged

            // ---- Send ▾ (the main click is always "Send to ManageBIM")
            var send = (SplitButton)panel.AddItem(new SplitButtonData("ManageBIMSendGroup", "Send to\nManageBIM"));
            send.IsSynchronizedWithCurrentItem = false;
            send.AddPushButton(B("ManageBIMSend", "Send to\nManageBIM", typeof(SendCommand),
                "Send the 3D view straight into ManageBIM (opens it if needed). Send again to update the model live.",
                "Exports the active 3D view (or {3D}) without any dialog and opens it in ManageBIM. If ManageBIM is already open with this project, the model is replaced in place, keeping the selection, hidden elements and the camera."));
            send.AddPushButton(B("ManageBIMSendSelection", "Send selection", typeof(SendSelectionCommand), "Send only the selected Revit elements to ManageBIM (no model change)", "Exports the elements currently selected in Revit to ManageBIM without modifying the source model."));
            send.AddSeparator();
            send.AddPushButton(B("ManageBIMExportBimc", "Export BIMC…", typeof(ExportCommand), "Export the 3D view to a ManageBIM model cache (.bimc)", "Writes every visible element of the active 3D view with geometry, colours, level and all parameters into a .bimc file - like a Navisworks NWC export."));

            // ---- Coordinate ▾ (everything that comes back from ManageBIM)
            var coord = (PulldownButton)panel.AddItem(new PulldownButtonData("ManageBIMCoordinate", "Coordinate")
            {
                ToolTip = "Bring issues, coordination objects and reference models from ManageBIM into Revit",
                LargeImage = large,
                Image = small,
            });
            coord.AddPushButton(B("ManageBIMIssues", "Issues / viewpoints", typeof(IssuesCommand), "Open a ManageBIM issue / viewpoint: 3D view with the same camera and section box, its elements selected", "Reads the viewpoints saved in ManageBIM and creates a 3D view 'ManageBIM - <issue>' with the camera, the section box and the issue's elements selected."));
            coord.AddPushButton(B("ManageBIMReturnIssues", "Return all issues", typeof(ReturnIssuesCommand), "Send one status (and an optional comment) back to ManageBIM for every issue at once", "The coordination meeting: after reviewing the issues, choose In progress / Resolved / Closed once and it is sent for all of them; the comments typed here are added in ManageBIM."));
            coord.AddPushButton(B("ManageBIMCoordination", "Coordination objects", typeof(CoordinationCommand), "Show the clearance zones, voids and placeholders sent from ManageBIM (display only)", "In ManageBIM: Coordination › Objects › Send to Revit. A preview window lists them with a top view; they are shown as transparent Generic Models and nothing in the model is cut or changed."));
            coord.AddPushButton(B("ManageBIMLevels", "Levels", typeof(LevelsCommand), "Create the levels sent from ManageBIM (and their floor plans) in the project", "In ManageBIM: View > Grids & Levels > Send Levels. The levels that are not in the project yet are created at the same elevations (shared coordinates), after a confirmation, in one step."));
            coord.AddPushButton(B("ManageBIMWalk", "Walk path", typeof(WalkCommand), "Turn the walk path drawn in ManageBIM into perspective 3D views along the path", "In ManageBIM: Viewpoint > Walk Path. The key frames become perspective 3D views at eye height, looking forward."));
            coord.AddPushButton(B("ManageBIMReference", "Reference model", typeof(ReferenceCommand), "Bring a model from ManageBIM in as reference geometry (Generic Models, pinned group)", "In ManageBIM: Output › Reference saves a .mbref file; this command creates one DirectShape per item, with its colour, in shared coordinates."));

            // ---- Live Link toggle (the button text shows the state)
            _liveLink = (PushButton)panel.AddItem(B("ManageBIMSync", "Live\nLink", typeof(SyncCommand), "Live Link: the selection follows ManageBIM and Navisworks, both ways (click again to stop)", "Elements are matched by UniqueId / IFC GUID, so the ManageBIM model must come from this Revit model. In ManageBIM turn it on in Select › Live Link › Sync Selection."));

            panel.AddSeparator();
            // ---- all commands, with descriptions
            panel.AddItem(B("ManageBIMHub", "ManageBIM", typeof(HubCommand),
                "All ManageBIM commands in one window",
                "Send, export, issues, coordination objects, reference models and the live selection link - each with a short description."));
            // tools\test-addins.ps1: only active with MANAGEBIM_AUTOTEST set
            AutoTest.Register(app);
            return Result.Succeeded;
        }

        public Result OnShutdown(UIControlledApplication app) => Result.Succeeded;

        private static PushButton _liveLink;

        /// <summary>The Live Link button says whether the link is running (instead of a dialog per click).</summary>
        public static void ShowLiveLinkState(bool on)
        {
            if (_liveLink == null) return;
            _liveLink.ItemText = on ? "Live Link\n● ON" : "Live\nLink";
            _liveLink.ToolTip = on
                ? "Live Link is ON: the selection follows ManageBIM and Navisworks, both ways, and the view zooms to it. Click to stop."
                : "Live Link: the selection follows ManageBIM and Navisworks, both ways (click again to stop)";
        }

        private static BitmapImage LoadImage(string path)
        {
            if (!File.Exists(path)) return null;
            var img = new BitmapImage();
            img.BeginInit();
            img.UriSource = new Uri(path);
            img.CacheOption = BitmapCacheOption.OnLoad;
            img.EndInit();
            return img;
        }
    }
}
