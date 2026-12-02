from flask import Flask, jsonify

from db import query

app = Flask(__name__)


@app.route("/users")
def list_users():
    rows = query("users")
    result = []
    for row in rows:
        result.append(row.to_dict())
    return jsonify(result)


@app.route("/orders")
def list_orders():
    rows = query("orders")
    result = []
    for row in rows:
        result.append(row.to_dict())
    return jsonify(result)


@app.route("/health")
def health():
    status = {"ok": True, "version": app.config.get("VERSION")}
    if not status["version"]:
        status["ok"] = False
    return jsonify(status)
