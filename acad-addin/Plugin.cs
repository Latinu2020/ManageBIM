using System;
using System.Windows.Input;
using Autodesk.AutoCAD.ApplicationServices;
using Autodesk.AutoCAD.Runtime;
using Autodesk.Windows;
using AcApp = Autodesk.AutoCAD.ApplicationServices.Core.Application;

[assembly: ExtensionApplication(typeof(ManageBIM.Acad.Plugin))]
[assembly: CommandClass(typeof(ManageBIM.Acad.Commands))]
// the reference commands (MBREFERENCE / MBREFRELOAD / MBREFUNLOAD): without this line AutoCAD / Plant 3D does not see them
[assembly: CommandClass(typeof(ManageBIM.Acad.RefCommands))]
[assembly: CommandClass(typeof(ManageBIM.Acad.LevelCommands))]

namespace ManageBIM.Acad
{
    /// <summary>Adds a "ManageBIM" ribbon tab with the export button when AutoCAD starts.</summary>
    public class Plugin : IExtensionApplication
    {
        public void Initialize()
        {
            try
            {
                if (ComponentManager.Ribbon != null) AddRibbon();
                else ComponentManager.ItemInitialized += OnItemInitialized;
            }
            catch { /* console-only AutoCAD (accoreconsole): no ribbon */ }
            try
            {
                AcApp.DocumentManager.MdiActiveDocument?.Editor.WriteMessage("\nManageBIM exporter loaded - command BIMCEXPORT (ribbon tab ManageBIM).\n");
            }
            catch { }
        }

        public void Terminate() { }

        private void OnItemInitialized(object sender, RibbonItemEventArgs e)
        {
            if (ComponentManager.Ribbon == null) return;
            ComponentManager.ItemInitialized -= OnItemInitialized;
            AddRibbon();
        }

        private static void AddRibbon()
        {
            RibbonControl ribbon = ComponentManager.Ribbon;
            foreach (RibbonTab t in ribbon.Tabs) if (t.Id == "MANAGEBIM_TAB") return;
            var tab = new RibbonTab { Title = "ManageBIM", Id = "MANAGEBIM_TAB" };
            // 0.30.14: one panel, two split buttons instead of five large buttons in two panels.
            // The top half always runs the first command; the arrow lists the rest.
            var src = new RibbonPanelSource { Title = "ManageBIM" };
            src.Items.Add(Split("send", "Send to\nManageBIM",
                Item("send", "Send to ManageBIM", "_.BIMCSEND ", "Send the whole 3D model straight into ManageBIM (opens it if needed). Send again to update the model live in ManageBIM."),
                Item("export", "Export BIMC…", "_.BIMCEXPORT ", "Export the 3D model to a ManageBIM model cache (.bimc) with layers, colours, blocks and attributes"),
                Item("levels", "Import levels", "_.MBLEVELS ", "Bring the levels sent from ManageBIM (View › Grids & Levels › Send Levels) into the drawing: level lines, named UCS and the level on each object")));
            // references from ManageBIM (.mbref): attach / reload / detach, as with XREF
            src.Items.Add(Split("ref_attach", "Reference",
                Item("ref_attach", "Attach reference", "_.MBREFERENCE ", "Attach a model from ManageBIM (Output › Reference, .mbref) as 3D meshes on a locked layer"),
                Item("ref_reload", "Reload reference", "_.MBREFRELOAD ", "Reload a ManageBIM reference after updating the .mbref file in ManageBIM"),
                Item("ref_detach", "Detach reference", "_.MBREFUNLOAD ", "Remove a ManageBIM reference (its meshes and layer)")));
            tab.Panels.Add(new RibbonPanel { Source = src });
            ribbon.Tabs.Add(tab);
        }

        private static RibbonButton Item(string icon, string text, string cmd, string tip) => new RibbonButton
        {
            Text = text,
            ShowText = true,
            ShowImage = true,
            Size = RibbonItemSize.Standard,
            CommandParameter = cmd,
            CommandHandler = new SendCommand(),
            ToolTip = tip,
            LargeImage = Icons.Command(icon, 32),
            Image = Icons.Command(icon, 16),
        };

        private static RibbonSplitButton Split(string icon, string text, params RibbonButton[] items)
        {
            var sb = new RibbonSplitButton
            {
                Text = text,
                ShowText = true,
                ShowImage = true,
                Size = RibbonItemSize.Large,
                Orientation = System.Windows.Controls.Orientation.Vertical,
                IsSplit = true,
                // keep the first command on the top half instead of the last one used
                IsSynchronizedWithCurrentItem = false,
                ListStyle = RibbonSplitButtonListStyle.List,
                LargeImage = Icons.Command(icon, 32),
                Image = Icons.Command(icon, 16),
            };
            foreach (var i in items) sb.Items.Add(i);
            sb.Current = items[0];
            // not synchronized with the current item, the top half runs only its own command
            sb.CommandParameter = items[0].CommandParameter;
            sb.CommandHandler = items[0].CommandHandler;
            return sb;
        }
    }

    internal class SendCommand : ICommand
    {
#pragma warning disable 67
        public event EventHandler CanExecuteChanged;
#pragma warning restore 67
        public bool CanExecute(object parameter) => true;
        public void Execute(object parameter)
        {
            Document doc = AcApp.DocumentManager.MdiActiveDocument;
            if (doc == null) return;
            string cmd = (parameter as RibbonButton)?.CommandParameter as string ?? "_.BIMCEXPORT ";
            doc.SendStringToExecute(cmd, true, false, false);
        }
    }

    /// <summary>Ribbon icons drawn in code (no resource files to lose).</summary>
    internal static class Icons
    {
        public static System.Windows.Media.ImageSource Large() => Draw(32);

        /// <summary>The command icon embedded in the DLL (acad-addin\Icons\mb_&lt;name&gt;_&lt;size&gt;.png,
        /// made by `cargo run --example command_icons`); the drawn ManageBIM cube if it is missing.</summary>
        public static System.Windows.Media.ImageSource Command(string name, int size)
        {
            try
            {
                var asm = System.Reflection.Assembly.GetExecutingAssembly();
                using (var s = asm.GetManifestResourceStream("ManageBIM.Acad.Icons.mb_" + name + "_" + size + ".png"))
                {
                    if (s != null)
                    {
                        var img = new System.Windows.Media.Imaging.BitmapImage();
                        img.BeginInit();
                        img.CacheOption = System.Windows.Media.Imaging.BitmapCacheOption.OnLoad;
                        img.StreamSource = s;
                        img.EndInit();
                        img.Freeze();
                        return img;
                    }
                }
            }
            catch { }
            return Draw(size);
        }
        public static System.Windows.Media.ImageSource Small() => Draw(16);

        private static System.Windows.Media.ImageSource Draw(int n)
        {
            var dv = new System.Windows.Media.DrawingVisual();
            using (var dc = dv.RenderOpen())
            {
                var blue = new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromRgb(59, 130, 246));
                double s = n / 32.0;
                dc.DrawRoundedRectangle(blue, null, new System.Windows.Rect(2 * s, 2 * s, 28 * s, 28 * s), 5 * s, 5 * s);
                var pen = new System.Windows.Media.Pen(System.Windows.Media.Brushes.White, 2.2 * s);
                // small isometric box
                dc.DrawLine(pen, new System.Windows.Point(16 * s, 7 * s), new System.Windows.Point(25 * s, 12 * s));
                dc.DrawLine(pen, new System.Windows.Point(16 * s, 7 * s), new System.Windows.Point(7 * s, 12 * s));
                dc.DrawLine(pen, new System.Windows.Point(7 * s, 12 * s), new System.Windows.Point(16 * s, 17 * s));
                dc.DrawLine(pen, new System.Windows.Point(25 * s, 12 * s), new System.Windows.Point(16 * s, 17 * s));
                dc.DrawLine(pen, new System.Windows.Point(7 * s, 12 * s), new System.Windows.Point(7 * s, 21 * s));
                dc.DrawLine(pen, new System.Windows.Point(25 * s, 12 * s), new System.Windows.Point(25 * s, 21 * s));
                dc.DrawLine(pen, new System.Windows.Point(16 * s, 17 * s), new System.Windows.Point(16 * s, 26 * s));
                dc.DrawLine(pen, new System.Windows.Point(7 * s, 21 * s), new System.Windows.Point(16 * s, 26 * s));
                dc.DrawLine(pen, new System.Windows.Point(25 * s, 21 * s), new System.Windows.Point(16 * s, 26 * s));
            }
            var bmp = new System.Windows.Media.Imaging.RenderTargetBitmap(n, n, 96, 96, System.Windows.Media.PixelFormats.Pbgra32);
            bmp.Render(dv);
            bmp.Freeze();
            return bmp;
        }
    }
}
