
static_local_array_init_bounds.x64:	file format elf64-x86-64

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
               	cmpl	$0x11, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x22, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x33, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x44, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpb	$0x61, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x63, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpb	$0x61, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x62, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpl	$0x78, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x79, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x7a, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpl	$0x78, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x79, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	xorl	%eax, %eax
               	retq
