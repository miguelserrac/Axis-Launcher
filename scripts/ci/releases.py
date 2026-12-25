"""Imita en local las releases de AxisHub en GitHub, solo para probar la autoactualización.

Uso: python releases.py <puerto> <etiqueta> <carpeta con los archivos>
"""

import http.server
import pathlib
import sys

PORT, TAG, FOLDER = int(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3])
REPO = "/miguelserrac/Axis-Launcher/releases/"


class Handler(http.server.BaseHTTPRequestHandler):
    def do_HEAD(self):
        self.reply(body=False)

    def do_GET(self):
        self.reply(body=True)

    def reply(self, body):
        latest, tagged = REPO + "latest/download/", f"{REPO}download/{TAG}/"
        if self.path.startswith(latest):
            self.send_response(302)
            self.send_header("Location", tagged + self.path[len(latest):])
            self.send_header("Content-Length", "0")
            return self.end_headers()
        file = FOLDER / self.path[len(tagged):] if self.path.startswith(tagged) else None
        if file is None or not file.is_file():
            self.send_response(404)
            self.send_header("Content-Length", "0")
            return self.end_headers()
        data = file.read_bytes()
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        if body:
            self.wfile.write(data)


http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
