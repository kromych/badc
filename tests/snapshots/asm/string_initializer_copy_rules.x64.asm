
string_initializer_copy_rules.x64:	file format elf64-x86-64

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
               	cmpb	$0x61, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpb	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpb	$0x61, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x63, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x71, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpb	$0x61, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x63, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpb	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpb	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	cmpb	$0x63, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x66, <rip> # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	cmpb	$0x67, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	cmpl	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	cmpl	$0x63, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x66, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	cmpl	$0x67, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	cmpl	$0x68, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x69, <rip> # <addr>
               	je	<addr>
               	movl	$0x13, %eax
               	retq
               	cmpl	$0x69, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	cmpb	$0x78, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	cmpb	$0x79, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	cmpl	$0x69, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x18, %eax
               	retq
               	xorl	%eax, %eax
               	retq
