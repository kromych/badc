
struct_arg_by_stack.x64:	file format elf64-x86-64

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
               	movq	$0x7, <rip> # <addr>
               	movq	$0xb, <rip> # <addr>
               	movq	$0x16, <rip> # <addr>
               	movq	$0x21, <rip> # <addr>
               	movq	$0x2c, <rip> # <addr>
               	movq	$0x5, <rip> # <addr>
               	movq	$0x6, <rip> # <addr>
               	cmpq	$0x7, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpq	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x16, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x21, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x2c, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpq	$0x5, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x3, %eax
               	retq
