
pointer_constant_arithmetic.x64:	file format elf64-x86-64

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
               	cmpq	$0x310, <rip> # imm = 0x310
                                                # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpq	$0x304, <rip> # imm = 0x304
                                                # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpq	$0x2f0, <rip> # imm = 0x2F0
                                                # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpq	$0x310, <rip> # imm = 0x310
                                                # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpq	$0x301, <rip> # imm = 0x301
                                                # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpq	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpq	$0x1020, <rip> # imm = 0x1020
                                                # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %eax
               	retq
               	cmpq	$0x40c, <rip> # imm = 0x40C
                                                # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpq	$0x110, <rip> # imm = 0x110
                                                # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	xorl	%eax, %eax
               	retq
