from flask import Flask, jsonify
import requests

app = Flask(__name__)


@app.route("/")
def index():
    return "ok"


@app.get("/users/<int:user_id>")
def show_user(user_id: int):
    return jsonify(id=user_id)


@app.route("/users", methods=["POST"])
def create_user():
    return jsonify(created=True), 201


def sync_users():
    return requests.get("/api/users").json()
