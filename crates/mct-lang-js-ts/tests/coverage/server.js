const express = require("express");
const axios = require("axios");

const app = express();

function listUsers(req, res) {
  res.json([]);
}

app.get("/users", listUsers);

app.post("/users/:id", function updateUser(req, res) {
  res.sendStatus(204);
});

async function syncUsers() {
  const response = await fetch("/api/users");
  await axios.post("/api/audit", { ok: true });
  return response.json();
}

module.exports = { app, syncUsers };
