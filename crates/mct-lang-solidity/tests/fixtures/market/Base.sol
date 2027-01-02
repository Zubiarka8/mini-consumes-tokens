// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

abstract contract Base {
    enum Phase {
        Idle,
        Live
    }

    uint256 internal total;
    Phase internal phase;

    constructor(uint256 start) {
        total = start;
    }

    modifier whenLive() {
        require(phase == Phase.Live);
        _;
    }

    function close() public virtual {
        phase = Phase.Idle;
    }
}
