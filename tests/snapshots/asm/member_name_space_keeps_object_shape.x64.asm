
member_name_space_keeps_object_shape.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	movabsq	$0x100000000, %rax      # imm = 0x100000000
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x300000002, %rax      # imm = 0x300000002
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x500000004, %rax      # imm = 0x500000004
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x700000006, %rax      # imm = 0x700000006
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x900000008, %rax      # imm = 0x900000008
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xb0000000a, %rax      # imm = 0xB0000000A
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xd0000000c, %rax      # imm = 0xD0000000C
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xf0000000e, %rax      # imm = 0xF0000000E
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1100000010, %rax     # imm = 0x1100000010
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1300000012, %rax     # imm = 0x1300000012
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1500000014, %rax     # imm = 0x1500000014
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1700000016, %rax     # imm = 0x1700000016
               	movq	%rax, <rip> # <addr>
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x300000002, %rcx      # imm = 0x300000002
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0xb0000000a, %rcx      # imm = 0xB0000000A
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0xd0000000c, %rcx      # imm = 0xD0000000C
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x1500000014, %rcx     # imm = 0x1500000014
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x1700000016, %rcx     # imm = 0x1700000016
               	movq	%rcx, <rip> # <addr>
               	retq
