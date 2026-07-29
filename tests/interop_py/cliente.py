"""Cliente gRPC de Python (grpcio sin tocar) contra el servidor wasm.

Ronda 2 de la interop: grpcio real -> `echo_server.wasm`. Ver README.md.
"""

import sys

import grpc

import eco_pb2
import eco_pb2_grpc

ESPERADO = "eco: grpcio"


def main():
    canal = grpc.insecure_channel("127.0.0.1:9100")
    stub = eco_pb2_grpc.EcoStub(canal)
    respuesta = stub.Invoca(eco_pb2.Peticion(nombre="grpcio"), timeout=8)
    print("respuesta:", respuesta.nombre)
    if respuesta.nombre != ESPERADO:
        print(f'INESPERADO: se esperaba "{ESPERADO}"', file=sys.stderr)
        return 1
    print("OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
