local M = {}

local function same_file_helper(n)
  return n + 1
end

local function unused_local(n)
  return n
end

function M.used(n)
  return same_file_helper(n)
end

function M.unused(n)
  return n * 2
end

function global_used(n)
  return n - 1
end

function global_unused()
  return 0
end

local Account = {}
Account.__index = Account

function Account.new(balance)
  return setmetatable({ balance = balance }, Account)
end

function Account:deposit(amount)
  self.balance = self.balance + amount
end

local handlers = {
  save = function(x) return x end,
}

local function on_click(event)
  return event
end

register("click", on_click)

M.Account = Account
M.handlers = handlers
return M
