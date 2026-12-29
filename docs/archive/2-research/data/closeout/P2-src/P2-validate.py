#!/usr/bin/env python3
"""P2 — minimal JSON Schema (draft 2020-12 subset) validator.

Supports exactly the keywords used by R2-schema-intentframe.json and
R2-schema-contract.json: $ref/$defs, type (string, or list incl 'null'),
properties, required, additionalProperties (bool or schema), enum, const,
pattern (re.search semantics), minLength/maxLength, minimum/maximum,
minItems/maxItems, items, oneOf, anyOf, allOf, format (date-time: shape check).

Not a general validator: unsupported keywords are ignored deliberately and
listed in UNSUPPORTED so that a schema drift is visible.
"""
import re

UNSUPPORTED = set()


def _resolve(ref, root):
    if not ref.startswith("#/"):
        raise ValueError(f"unsupported $ref {ref}")
    node = root
    for part in ref[2:].split("/"):
        node = node[part]
    return node


def _type_ok(value, t):
    if t == "null":
        return value is None
    if t == "string":
        return isinstance(value, str)
    if t == "integer":
        return isinstance(value, int) and not isinstance(value, bool)
    if t == "number":
        return isinstance(value, (int, float)) and not isinstance(value, bool)
    if t == "boolean":
        return isinstance(value, bool)
    if t == "array":
        return isinstance(value, list)
    if t == "object":
        return isinstance(value, dict)
    raise ValueError(f"unknown type {t}")


def validate(doc, schema, root=None, path="$"):
    """Return a list of (path, message) errors; empty list means valid."""
    if root is None:
        root = schema
    errs = []
    if not isinstance(schema, dict):
        return errs
    if "$ref" in schema:
        return validate(doc, _resolve(schema["$ref"], root), root, path)

    if "type" in schema:
        types = schema["type"] if isinstance(schema["type"], list) else [schema["type"]]
        if not any(_type_ok(doc, t) for t in types):
            return [(path, f"type: expected {types}, got {type(doc).__name__}")]

    if "const" in schema and doc != schema["const"]:
        errs.append((path, f"const: expected {schema['const']!r}, got {doc!r}"))
    if "enum" in schema and doc not in schema["enum"]:
        errs.append((path, f"enum: {doc!r} not in {schema['enum']}"))

    if isinstance(doc, str):
        if "pattern" in schema and re.search(schema["pattern"], doc) is None:
            errs.append((path, f"pattern: {doc[:60]!r} does not match {schema['pattern']}"))
        if "minLength" in schema and len(doc) < schema["minLength"]:
            errs.append((path, f"minLength: {len(doc)} < {schema['minLength']}"))
        if "maxLength" in schema and len(doc) > schema["maxLength"]:
            errs.append((path, f"maxLength: {len(doc)} > {schema['maxLength']}"))
        if schema.get("format") == "date-time":
            if not re.match(r"^\d{4}-\d{2}-\d{2}[Tt]\d{2}:\d{2}:\d{2}(\.\d+)?([Zz]|[+-]\d{2}:\d{2})$", doc):
                errs.append((path, f"format date-time: {doc!r}"))

    if isinstance(doc, (int, float)) and not isinstance(doc, bool):
        if "minimum" in schema and doc < schema["minimum"]:
            errs.append((path, f"minimum: {doc} < {schema['minimum']}"))
        if "maximum" in schema and doc > schema["maximum"]:
            errs.append((path, f"maximum: {doc} > {schema['maximum']}"))

    if isinstance(doc, list):
        if "minItems" in schema and len(doc) < schema["minItems"]:
            errs.append((path, f"minItems: {len(doc)} < {schema['minItems']}"))
        if "maxItems" in schema and len(doc) > schema["maxItems"]:
            errs.append((path, f"maxItems: {len(doc)} > {schema['maxItems']}"))
        if "items" in schema:
            for i, item in enumerate(doc):
                errs.extend(validate(item, schema["items"], root, f"{path}[{i}]"))

    if isinstance(doc, dict):
        props = schema.get("properties", {})
        for req in schema.get("required", []):
            if req not in doc:
                errs.append((path, f"required: missing {req!r}"))
        ap = schema.get("additionalProperties", True)
        for k, v in doc.items():
            if k in props:
                errs.extend(validate(v, props[k], root, f"{path}.{k}"))
            elif ap is False:
                errs.append((path, f"additionalProperties: unexpected {k!r}"))
            elif isinstance(ap, dict):
                errs.extend(validate(v, ap, root, f"{path}.{k}"))

    for kw in ("oneOf", "anyOf"):
        if kw in schema:
            branches = schema[kw]
            results = [validate(doc, b, root, path) for b in branches]
            ok = [i for i, r in enumerate(results) if not r]
            if kw == "oneOf" and len(ok) != 1:
                detail = "; ".join(f"branch {i}: {results[i][0][1]}" for i in range(len(branches)) if results[i])
                errs.append((path, f"oneOf: matched {len(ok)} branches (need 1) [{detail[:300]}]"))
            if kw == "anyOf" and not ok:
                errs.append((path, "anyOf: matched 0 branches"))
    if "allOf" in schema:
        for b in schema["allOf"]:
            errs.extend(validate(doc, b, root, path))

    known = {"$schema", "$id", "$defs", "title", "description", "type", "properties", "required",
             "additionalProperties", "enum", "const", "pattern", "minLength", "maxLength",
             "minimum", "maximum", "minItems", "maxItems", "items", "oneOf", "anyOf", "allOf",
             "format", "$ref", "default", "examples"}
    for k in schema:
        if k not in known:
            UNSUPPORTED.add(k)
    return errs


if __name__ == "__main__":
    import json, sys
    schema = json.load(open(sys.argv[1]))
    doc = json.loads(sys.argv[2])
    e = validate(doc, schema)
    print(json.dumps({"valid": not e, "errors": e[:8], "unsupported_keywords_seen": sorted(UNSUPPORTED)}))
