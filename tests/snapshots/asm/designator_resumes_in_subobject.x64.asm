
designator_resumes_in_subobject.x64:	file format elf64-x86-64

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
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpb	$0x78, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	xorl	%eax, %eax
               	retq
