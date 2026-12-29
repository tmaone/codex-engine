// Minimal host probe driver: converts a JSON Schema to GBNF using the
// json_schema_to_grammar() exported by Homebrew llama.cpp 1.2.0's libllama-common.
// Built only for research probe R-IMPL-2; not part of the repo.
#include "json.h"

#include <chrono>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>

std::string json_schema_to_grammar(const common_json & schema, bool force_gbnf);

int main(int argc, char ** argv) {
    if (argc < 2) {
        std::fprintf(stderr, "usage: %s schema.json [force_gbnf:0|1]\n", argv[0]);
        return 2;
    }
    bool force_gbnf = (argc > 2) ? (std::string(argv[2]) != "0") : false;
    std::ifstream in(argv[1]);
    std::stringstream ss;
    ss << in.rdbuf();
    common_json schema = common_json::parse(ss.str());
    auto t0 = std::chrono::steady_clock::now();
    std::string out;
    try {
        out = json_schema_to_grammar(schema, force_gbnf);
    } catch (const std::exception & e) {
        auto us = std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - t0).count();
        std::fprintf(stderr, "CONVERSION_FAILED: %s (us=%lld)\n", e.what(), (long long) us);
        return 3;
    }
    auto us = std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - t0).count();
    // rule count: lines with '::=' at top level, plus top-level alternations of the root are counted
    size_t rules = 0, lines = 0, bytes = out.size();
    std::istringstream os(out);
    std::string line;
    while (std::getline(os, line)) {
        lines++;
        if (line.find("::=") != std::string::npos) rules++;
    }
    std::fprintf(stderr, "OK bytes=%zu lines=%zu rules=%zu us=%lld\n", bytes, lines, rules, (long long) us);
    std::fwrite(out.data(), 1, out.size(), stdout);
    return 0;
}
