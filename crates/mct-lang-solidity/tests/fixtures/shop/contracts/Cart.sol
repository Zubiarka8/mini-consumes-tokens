// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./Logger.sol";

contract Cart {
    Logger private logger;
    uint256 public count;

    constructor(Logger initial) {
        logger = initial;
    }

    function add() public {
        count += 1;
        logger.log("added");
    }

    function remove() public {
        count -= 1;
        logger.log("removed");
    }
}
