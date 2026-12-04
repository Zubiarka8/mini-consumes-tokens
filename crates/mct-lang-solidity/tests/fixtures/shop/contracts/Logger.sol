// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

contract Logger {
    event Logged(string message);

    function log(string memory message) public {
        emit Logged(message);
    }

    function warn(string memory message) public {
        log(message);
    }
}
