local util = require("util")

local account = util.Account.new(10)
account:deposit(5)
print(util.used(1), global_used(2))
