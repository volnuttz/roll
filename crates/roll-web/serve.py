#!/usr/bin/env python3
"""Serve the web build locally the way GitHub Pages will: under /roll/.

    trunk build --release --public-url /roll/ --dist dist
    python3 serve.py            # http://localhost:8080/roll/
    python3 serve.py --port 9000 --dist path/to/dist

`/` redirects to `/roll/`, `.wasm` is served as `application/wasm` (needed for
streaming compilation), and caching is off so a rebuild shows on reload.
"""

import argparse
import errno
import functools
import http.server
import os
import sys

BASE = "/roll/"


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
    }

    def do_GET(self):
        if self.path in ("/", BASE.rstrip("/")):
            self.send_response(302)
            self.send_header("Location", BASE)
            self.end_headers()
            return
        if not self.path.startswith(BASE):
            self.send_error(404, f"The app is served under {BASE}")
            return
        self.path = "/" + self.path[len(BASE):]
        super().do_GET()

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument("--bind", default="0.0.0.0", help="address to listen on")
    parser.add_argument("--dist", default=os.path.join(here, "dist"), help="trunk's output")
    args = parser.parse_args()

    if not os.path.isfile(os.path.join(args.dist, "index.html")):
        sys.exit(f"No index.html in {args.dist}: run `trunk build` first.")

    handler = functools.partial(Handler, directory=args.dist)
    try:
        server = http.server.ThreadingHTTPServer((args.bind, args.port), handler)
    except OSError as error:
        if error.errno == errno.EADDRINUSE:
            sys.exit(
                f"Port {args.port} is already in use (another server?). "
                f"Stop it, or pick another port: python3 serve.py --port {args.port + 1}"
            )
        raise
    with server:
        print(f"Serving {args.dist}")
        print(f"Open http://localhost:{args.port}{BASE}", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
