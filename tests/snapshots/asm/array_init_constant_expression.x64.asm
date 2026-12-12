
array_init_constant_expression.x64:	file format elf64-x86-64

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
               	cmpl	$0x10, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	cmpl	$0x80, <rip> # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	cmpl	$0x90, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	cmpl	$0x94, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	cmpl	$0x10, <rip> # <addr>
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	cmpl	$0x100, <rip> # imm = 0x100
                                                # <addr>
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	cmpl	$0x40, <rip> # <addr>
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	cmpl	$0x11, <rip> # <addr>
               	je	<addr>
               	movl	$0x13, %eax
               	retq
               	cmpl	$0x70, <rip> # <addr>
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	cmpl	$0x30, <rip> # <addr>
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	cmpl	$0x90, <rip> # <addr>
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	cmpl	$0x10, <rip> # <addr>
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x18, %eax
               	retq
               	cmpl	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0x19, %eax
               	retq
               	xorl	%eax, %eax
               	retq
