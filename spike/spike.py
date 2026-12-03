#!/usr/bin/env python3
"""Tinydial — étape 0 : spike de l'API Spotify (stdlib uniquement).

Usage : python3 spike/spike.py <CLIENT_ID>

Le token reste en mémoire (rien n'est écrit sur disque).
"""

import base64
import hashlib
import http.server
import json
import secrets
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import webbrowser

PORT = 8765
REDIRECT_URI = f"http://127.0.0.1:{PORT}/callback"
SCOPES = "user-read-playback-state user-modify-playback-state"
API = "https://api.spotify.com/v1"

token = None


# ---------------------------------------------------------------- auth (PKCE)

def login(client_id):
    verifier = secrets.token_urlsafe(64)[:96]
    challenge = base64.urlsafe_b64encode(
        hashlib.sha256(verifier.encode()).digest()
    ).rstrip(b"=").decode()
    state = secrets.token_urlsafe(16)
    result = {}

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            q = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
            if not self.path.startswith("/callback"):
                self.send_response(404)
                self.end_headers()
                return
            if q.get("state", [None])[0] != state:
                result["error"] = "state mismatch"
            elif "error" in q:
                result["error"] = q["error"][0]
            else:
                result["code"] = q["code"][0]
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            msg = "Connecté, vous pouvez fermer cet onglet." if "code" in result \
                else f"Erreur : {result.get('error')}"
            self.wfile.write(msg.encode())

        def log_message(self, *a):
            pass

    server = http.server.HTTPServer(("127.0.0.1", PORT), Handler)
    url = "https://accounts.spotify.com/authorize?" + urllib.parse.urlencode({
        "client_id": client_id,
        "response_type": "code",
        "redirect_uri": REDIRECT_URI,
        "code_challenge_method": "S256",
        "code_challenge": challenge,
        "scope": SCOPES,
        "state": state,
    })
    print("Ouverture du navigateur pour la connexion Spotify…")
    webbrowser.open(url)
    while not result:
        server.handle_request()
    server.server_close()
    if "error" in result:
        sys.exit(f"Échec de la connexion : {result['error']}")

    body = urllib.parse.urlencode({
        "grant_type": "authorization_code",
        "code": result["code"],
        "redirect_uri": REDIRECT_URI,
        "client_id": client_id,
        "code_verifier": verifier,
    }).encode()
    req = urllib.request.Request(
        "https://accounts.spotify.com/api/token", data=body,
        headers={"Content-Type": "application/x-www-form-urlencoded"})
    with urllib.request.urlopen(req, timeout=10) as r:
        data = json.load(r)
    print(f"✅ Connecté. Scopes accordés : {data.get('scope')} · "
          f"expire dans {data.get('expires_in')} s · "
          f"refresh_token présent : {'refresh_token' in data}")
    return data["access_token"]


# ---------------------------------------------------------------- HTTP

def call(method, path, params=None, quiet=False, body=None):
    """Renvoie (status, corps brut, durée ms). Affiche tout pour le spike."""
    url = API + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, method=method,
                                 headers={"Authorization": f"Bearer {token}"})
    if method in ("PUT", "POST"):
        req.data = b""
    if body is not None:
        req.data = json.dumps(body).encode()
        req.add_header("Content-Type", "application/json")
    t0 = time.monotonic()
    try:
        with urllib.request.urlopen(req, timeout=5) as r:
            status, raw = r.status, r.read().decode(errors="replace")
    except urllib.error.HTTPError as e:
        status, raw = e.code, e.read().decode(errors="replace")
        if e.code == 429:
            raw += f"  [Retry-After: {e.headers.get('Retry-After')}]"
    ms = (time.monotonic() - t0) * 1000
    if not quiet:
        shown = raw if len(raw) < 300 else raw[:300] + "…"
        print(f"  → {method} {path} {params or ''} : {status} en {ms:.0f} ms"
              f" · corps : {shown!r}")
    return status, raw, ms


def state(quiet=True):
    status, raw, _ = call("GET", "/me/player",
                          {"additional_types": "episode"}, quiet=quiet)
    if status == 204 or not raw:
        return None
    return json.loads(raw) if status == 200 else None


def show_state():
    s = state(quiet=False)
    if not s:
        print("  Aucun appareil actif (204).")
        return
    d = s["device"]
    item = s.get("item") or {}
    artists = ", ".join(a["name"] for a in item.get("artists", [])) \
        or (item.get("show") or {}).get("name", "")
    print(f"  Appareil   : {d['name']} ({d['type']}) · id={d['id']}")
    print(f"  Volume     : {d.get('volume_percent')} % · "
          f"supports_volume={d.get('supports_volume')} · "
          f"is_restricted={d.get('is_restricted')}")
    print(f"  Lecture    : is_playing={s['is_playing']} · "
          f"progress={s.get('progress_ms')} ms")
    print(f"  Morceau    : {item.get('name')} – {artists} "
          f"({s.get('currently_playing_type')})")
    print(f"  Disallows  : {s.get('actions', {}).get('disallows')}")


# ---------------------------------------------------------------- tests

def set_volume_and_measure(target):
    target = max(0, min(100, target))
    status, _, _ = call("PUT", "/me/player/volume",
                        {"volume_percent": target})
    if not 200 <= status < 300:
        return
    t0 = time.monotonic()
    while time.monotonic() - t0 < 6:
        s = state()
        v = s and s["device"].get("volume_percent")
        if v == target:
            print(f"  ⏱  GET renvoie {target} % après "
                  f"{(time.monotonic() - t0) * 1000:.0f} ms")
            return
        time.sleep(0.25)
    print(f"  ⚠️  après 6 s, GET renvoie toujours {v} % (cible {target} %)")


def step_volume(delta):
    s = state()
    if not s:
        print("  Aucun appareil actif.")
        return
    cur = s["device"].get("volume_percent")
    print(f"  Volume actuel {cur} % → {cur + delta} %")
    set_volume_and_measure(cur + delta)


def toggle():
    s = state()
    if not s:
        print("  Aucun appareil actif.")
        return
    call("PUT", "/me/player/pause" if s["is_playing"] else "/me/player/play")


def double_pause():
    print("  Envoi de pause deux fois de suite (lecteur déjà en pause au 2e) :")
    call("PUT", "/me/player/pause")
    time.sleep(1)
    call("PUT", "/me/player/pause")


def previous_test():
    s = state()
    if not s:
        print("  Aucun appareil actif.")
        return
    before = (s.get("item") or {}).get("name")
    print(f"  Avant : « {before} » à {s.get('progress_ms')} ms")
    call("POST", "/me/player/previous")
    time.sleep(1.2)
    s = state()
    after = (s.get("item") or {}).get("name") if s else None
    verdict = "même morceau (retour au début)" if after == before \
        else "morceau précédent"
    print(f"  Après : « {after} » à {s and s.get('progress_ms')} ms → {verdict}")


def next_test():
    s = state()
    before = s and (s.get("item") or {}).get("name")
    call("POST", "/me/player/next")
    for delay in (0.4, 1.0, 2.0):
        time.sleep(delay)
        s = state()
        after = s and (s.get("item") or {}).get("name")
        if after != before:
            print(f"  Nouveau morceau visible après ~{delay} s : « {after} »")
            return
    print("  ⚠️ morceau inchangé après ~3,4 s")


def devices():
    status, raw, _ = call("GET", "/me/player/devices", quiet=True)
    if status != 200:
        print(f"  {status} {raw}")
        return
    for d in json.loads(raw)["devices"]:
        print(f"  {'▶' if d['is_active'] else ' '} {d['name']} ({d['type']}) · "
              f"vol={d.get('volume_percent')} · "
              f"supports_volume={d.get('supports_volume')} · "
              f"restricted={d.get('is_restricted')}")


def transfer(name):
    """Bascule la lecture vers l'appareil dont le nom commence par `name`."""
    status, raw, _ = call("GET", "/me/player/devices", quiet=True)
    if status != 200:
        print(f"  {status} {raw}")
        return
    match = [d for d in json.loads(raw)["devices"]
             if d["name"].lower().startswith(name.lower()) and d["id"]]
    if not match:
        print(f"  Aucun appareil « {name} » avec un id.")
        return
    call("PUT", "/me/player", body={"device_ids": [match[0]["id"]], "play": True})


MENU = """
Commandes :
  s        état du lecteur          d   liste des appareils
  + / -    volume ±5 (mesure du délai de propagation)
  v N      volume à N %
  p        play/pause               pp  test « pause » envoyé deux fois
  n        suivant                  b   précédent (lance-le à >3 s du début)
  t NOM    transférer la lecture vers l'appareil NOM (début du nom)
  q        quitter
"""


def main():
    global token
    if len(sys.argv) != 2:
        sys.exit("Usage : python3 spike/spike.py <CLIENT_ID>")
    token = login(sys.argv[1])
    print(MENU)
    actions = {"s": show_state, "d": devices, "+": lambda: step_volume(5),
               "-": lambda: step_volume(-5), "p": toggle, "pp": double_pause,
               "n": next_test, "b": previous_test}
    while True:
        try:
            cmd = input("> ").strip()
        except (EOFError, KeyboardInterrupt):
            break
        if cmd == "q":
            break
        if cmd.startswith("v "):
            try:
                set_volume_and_measure(int(cmd[2:]))
            except ValueError:
                print("  Usage : v 40")
        elif cmd.startswith("t "):
            transfer(cmd[2:].strip())
        elif cmd in actions:
            actions[cmd]()
        elif cmd:
            print(MENU)


if __name__ == "__main__":
    main()
