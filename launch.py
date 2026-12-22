import threading
import time
import urllib.request
import webbrowser
import uvicorn

url = "http://127.0.0.1:8787/"


def ready():
    try:
        with urllib.request.urlopen(url, timeout=1) as r:
            return b"<title>Stillwave</title>" in r.read()
    except OSError:
        return False


def open_app():
    for _ in range(60):
        if ready():
            webbrowser.open(url)
            return
        time.sleep(0.25)


if __name__ == "__main__":
    if ready():
        webbrowser.open(url)
    else:
        threading.Thread(target=open_app, daemon=True).start()
        uvicorn.run("server:app", host="127.0.0.1", port=8787)
