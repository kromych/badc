
init_leading_neg_arith.x64:	file format elf64-x86-64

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
               	cmpl	$0xffffb9b0, <rip> # imm = 0xFFFFB9B0
                                                # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0xffffaba0, <rip> # imm = 0xFFFFABA0
                                                # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0xffff9dcc, <rip> # imm = 0xFFFF9DCC
                                                # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$-0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	xorl	%eax, %eax
               	retq
