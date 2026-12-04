// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./Util.sol";

contract Main {
    Account private account;

    function run() public returns (uint256) {
        account = new Account();
        return usedHelper(3);
    }
}
