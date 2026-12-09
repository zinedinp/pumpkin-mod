# Client: world-generation

[`wit/client/deps/world-generation/ore-generation.wit`](../../../wit/client/deps/world-generation/ore-generation.wit) · server counterpart: planned, with the server's datapacks

`ore-generation.ores()` tells where ores generate, worked out from the placed features: per ore and dimension the expected blocks per chunk at each y, and the biomes it is limited to or more common in.

The client knows vanilla's world generation only. A server's own datapacks stay unseen until the server side serves them.
