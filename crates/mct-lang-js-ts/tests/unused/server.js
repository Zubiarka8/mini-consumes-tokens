const express = require("express");

const app = express();

function listUsers(req, res) {
  res.json([]);
}

function orphanHandler(req, res) {
  res.sendStatus(404);
}

app.get("/users", listUsers);

app.listen(3000);
