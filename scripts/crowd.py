#!/usr/bin/env python3
"""Fills the town with armed players who wander, to time a client in a crowd.
usage: scripts/crowd.py PORT COUNT SECONDS   (a dev server on 127.0.0.1)"""
import json
import random
import socket
import sys
import threading
import time

port, count, seconds = (int(arg) for arg in sys.argv[1:4])
GEAR = ["blade", "mail", "helm", "greaves", "shield"]


def play(index):
    dice = random.Random(index)
    link = socket.create_connection(("127.0.0.1", port))
    threading.Thread(target=lambda: [None for _ in iter(lambda: link.recv(65536), b"")], daemon=True).start()
    say = lambda **message: link.sendall((json.dumps(message) + "\n").encode())
    say(op="join", name=f"Crowd{index}", protocol=1)
    time.sleep(0.5)
    for skill in ("attack", "defence"):
        say(op="say", text=f"::level {skill} 60")
        time.sleep(0.3)
    for kind in GEAR:
        say(op="say", text=f"::give {kind} 1 {index % 3} 2")
        time.sleep(0.3)
        say(op="use", slot=1)
        time.sleep(0.3)
    end = time.time() + seconds
    while time.time() < end:
        say(op="walk", x=dice.randint(1, 9), y=dice.randint(4, 12))
        time.sleep(dice.uniform(1.5, 4))
    link.close()


players = [threading.Thread(target=play, args=(index,)) for index in range(count)]
for player in players:
    player.start()
for player in players:
    player.join()
