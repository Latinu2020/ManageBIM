using System;
using System.Windows.Forms;
using Autodesk.Navisworks.Api.Plugins;

namespace ManageBIM.Navis
{
    /// <summary>
    /// Starts the ManageBIM live MCP bridge automatically when Navisworks finishes loading the add-in,
    /// so no button has to be clicked. Toggle still works from the ManageBIM hub.
    /// </summary>
    [Plugin("ManageBIMAgentEvents", "MBIM", DisplayName = "ManageBIM live agent", ToolTip = "Starts the local live bridge (MCP) on load")]
    public class AgentEventWatcher : EventWatcherPlugin
    {
        public override void OnLoaded()
        {
            // let Navisworks finish initialising, then open the bridge on the UI thread
            var t = new Timer { Interval = 1500 };
            t.Tick += (s, e) =>
            {
                t.Stop();
                t.Dispose();
                try { if (!NavisAgent.IsOn) NavisAgent.Start(); }
                catch (Exception ex) { ManageBimLink.Log("Navisworks", "live bridge auto-start failed: " + ex.Message); }
            };
            t.Start();
        }

        public override void OnUnloading()
        {
            try { NavisAgent.Stop(); } catch { }
        }
    }
}
