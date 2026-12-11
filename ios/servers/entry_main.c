// Calls this server's own main() (login.cpp/char.cpp/map.cpp, linked into the same library). C, not C++: C++ does
// not allow a program to call main.
int main(int argc, char** argv);

int ra_embedded_call_main(int argc, char** argv) {
	return main(argc, argv);
}
