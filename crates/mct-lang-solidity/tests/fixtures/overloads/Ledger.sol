// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

abstract contract Ledger {
    event Posted(address who);

    function post(address who) internal {
        emit Posted(who);
    }

    function note(uint256 amount) internal virtual {}
}

abstract contract Journal is Ledger {
    function post(bool flag) internal {}
}
