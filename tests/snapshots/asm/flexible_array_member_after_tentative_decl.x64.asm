
flexible_array_member_after_tentative_decl.x64:	file format elf64-x86-64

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

<early_ref>:
               	leaq	<rip>, %rax # <addr>
               	retq

<main>:
               	cmpq	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpq	$0x5a5a5a5a, <rip> # imm = 0x5A5A5A5A
                                                # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpq	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpq	$0xb, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0xc, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0xd, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0xe, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0xf, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x10, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x11, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x12, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpq	$0x13, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x14, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movl	$0x3, %eax
               	retq
               	xorl	%eax, %eax
               	retq
