"""The exported web page in a headless browser: it loads, a note is written and saved as one page.

A duplicate name in its script once stopped the whole page, and no Rust test could see that.
Run: python packaging/ci/web_viewer_test.py   (CHROME=<path> to pick the browser)
"""
import http.server
import os
import pathlib
import queue
import shutil
import subprocess
import sys
import tempfile
import threading

ROOT = pathlib.Path(__file__).resolve().parents[2]

# nothing is checked on the drawing: a WebGL that does nothing keeps the test the same on any browser, without a GPU
NO_GPU = """<script>
(()=>{const fake=new Proxy({},{get:(_,k)=>/^[A-Z0-9_]+$/.test(k)?1:()=>1}),real=HTMLCanvasElement.prototype.getContext;
HTMLCanvasElement.prototype.getContext=function(kind,o){return kind==="webgl2"?fake:real.call(this,kind,o);};})();
</script>"""

CHECK = """<script>
addEventListener("load",async()=>{const say=t=>fetch("/result",{method:"POST",body:t});
try{const wait=ms=>new Promise(r=>setTimeout(r,ms));
  for(let i=0;i<150&&document.getElementById("tabs").hidden;i++)await wait(100);
  if(document.getElementById("tabs").hidden)throw "the model did not load: "+document.getElementById("load").textContent;
  localStorage.setItem("managebim-author","CI");
  const q=s=>document.querySelector("#pIss "+s);
  document.getElementById("tIssues").click();q(".iss .t").click();await wait(300);
  q("textarea[data-tx]").value="from the test";q("button[data-add]").click();
  if(!q(".iss").innerText.includes("Not sent yet"))throw "a new note is not marked as unsent";
  const files=[];
  dir={name:"t",queryPermission:async()=>"granted",getFileHandle:async()=>({createWritable:async()=>({write:async f=>files.push({name:f.name,text:await f.text()}),close:async()=>{}})})};
  await autoSave();
  const inPage=f=>JSON.parse(new DOMParser().parseFromString(f?f.text:"","text/html").getElementById("siteNotes")?.textContent||"{}").notes||[];
  if(inPage(files[0]).length!==1||inPage(files[0])[0].text!=="from the test")throw "saved: "+(files[0]&&files[0].name);
  await autoSave();
  if(files.length!==1)throw "the same note was saved twice";
  // "Save HTML": one file, the same name, with the model and the note inside
  await saveHtml();
  if(files.length!==2||files[1].name!==files[0].name||!files[1].name.endsWith(".html"))throw "not one .html file: "+files.map(f=>f.name);
  if(inPage(files[1]).length!==1)throw "the saved page has no note inside";
  if(!files[1].text.includes(DATA))throw "the saved page has no model";
  const page=new DOMParser().parseFromString(files[1].text,"text/html");
  notes={};document.getElementById("siteNotes").textContent=page.getElementById("siteNotes").textContent;readSaved();
  if(Object.values(notes)[0].list[0].text!=="from the test")throw "the saved page does not show its note";
  // a status sent, then set back to the one of the page: it is sent too
  const st=v=>{const e=q("select[data-st]");e.value=v;e.onchange();};
  const page0=meta.views[0].status,last=()=>inPage(files[files.length-1]).filter(n=>n.status).map(n=>n.status).join();
  st("Resolved");await autoSave();if(last()!=="Resolved")throw "status sent: "+last();
  st(page0);await autoSave();if(last()!==page0)throw "a status set back is not sent: "+last();
  // typing in a note is not a keyboard shortcut, and a list written again keeps the text
  document.getElementById("tClash").click();const c=s=>document.querySelector("#pClash "+s);c(".iss .t").click();
  const box=()=>c("textarea[data-ctx]");
  for(const key of "chimafx")box().dispatchEvent(new KeyboardEvent("keydown",{key,bubbles:true}));
  if(clSel<0||cutOn||measuring)throw "typing a note pressed the shortcuts";
  box().value="half a note";box().dispatchEvent(new Event("input",{bubbles:true}));renderClashes();
  if(box().value!=="half a note")throw "the text typed was lost";
  c("button[data-cadd]").click();if(box().value!==""||!c(".iss.on").innerText.includes("half a note"))throw "the note was not added";
  // the button of a narrow window (list / properties) keeps the chosen clash and its note
  document.getElementById("bIss").click();document.getElementById("bIss").click();
  if(clSel<0||document.getElementById("pClash").hidden||!c(".iss.on"))throw "the chosen clash was lost when the list came back";
  // the keyboard: a card is a button, the tree has one stop for Tab and the arrows move in it
  document.getElementById("tModel").click();const row=()=>document.activeElement,key=k=>row().dispatchEvent(new KeyboardEvent("keydown",{key:k,bubbles:true}));
  document.querySelector('#list .row[tabindex="0"]').focus();key("ArrowDown");key("ArrowRight");key("ArrowRight");key("Enter");
  if(sel<0||row().dataset.e!==String(sel))throw "the tree does not follow the keyboard";
  if(document.querySelectorAll('#list .row[tabindex="0"]').length!==1)throw "the tree has more than one stop for Tab";
  say("OK");
}catch(e){say("FAIL "+e);}});
</script>"""


def browser():
    found = [os.environ.get("CHROME")] + [shutil.which(n) for n in ("google-chrome", "chromium", "chromium-browser", "msedge")]
    found += [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe"]
    for p in found:
        if p and os.path.exists(p):
            return p
    sys.exit("no Chrome / Edge found - set CHROME=<path>")


def main():
    template = (ROOT / "src" / "web_viewer.html").read_text(encoding="utf-8")
    demo = (ROOT / "site" / "demo.html").read_text(encoding="utf-8")

    def filled(marker):
        # what the demo page has where the template has the marker
        i = template.index(marker)
        before, after = template[max(0, i - 40):i], template[i + len(marker):i + len(marker) + 40]
        a = demo.index(before) + len(before)
        return demo[a:demo.index(after, a)]

    data, title = filled("__DATA__"), filled("__TITLE__")
    page = template.replace("__TITLE__", title).replace("__DATA__", data, 1)
    if page != demo:
        sys.exit("site/demo.html is older than src/web_viewer.html - export the demo again")
    page = page.replace("<head>", "<head>" + NO_GPU, 1) + CHECK
    # the page sends its answer back: no timer guesses about when the model has loaded
    answer = queue.Queue()

    class Server(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(page.encode("utf-8"))

        def do_POST(self):
            answer.put(self.rfile.read(int(self.headers["Content-Length"])).decode("utf-8", "replace"))
            self.send_response(204)
            self.end_headers()

        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        args = [browser(), "--headless=new", "--no-first-run", f"--user-data-dir={tmp}", f"http://127.0.0.1:{server.server_port}/"]
        if sys.platform != "win32":
            args.insert(1, "--no-sandbox")
        chrome = subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            result = answer.get(timeout=90)
        except queue.Empty:
            result = "FAIL the page did not answer"
        finally:
            chrome.kill()
            chrome.wait()
    server.shutdown()
    print("web viewer:", result)
    sys.exit(0 if result == "OK" else 1)


if __name__ == "__main__":
    main()
