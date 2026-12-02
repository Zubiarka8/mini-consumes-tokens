const express = require("express");
const db = require("./db");

const app = express();

function listUsers(req, res) {
  const rows = db.query("users");
  const result = [];
  for (const row of rows) {
    result.push(row.toJSON());
  }
  res.json(result);
}

function listOrders(req, res) {
  const rows = db.query("orders");
  const result = [];
  for (const row of rows) {
    result.push(row.toJSON());
  }
  res.json(result);
}

function health(req, res) {
  const status = { ok: true, version: process.env.VERSION };
  if (!status.version) {
    status.ok = false;
  }
  res.json(status);
}

app.get("/users", listUsers);
app.get("/orders", listOrders);
app.get("/health", health);
