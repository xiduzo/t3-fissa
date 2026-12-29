const { getDefaultConfig } = require("expo/metro-config");

const { withNodesHere } = require("./dev/nodesHere");

const config = getDefaultConfig(__dirname);
const enhance = config.server.enhanceMiddleware;
config.server.enhanceMiddleware = (metro, server) => withNodesHere(enhance ? enhance(metro, server) : metro);

module.exports = config;
