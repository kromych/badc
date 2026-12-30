
multidim_array_value.x64:	file format elf64-x86-64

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

<one>:
               	movl	$0x1, %eax
               	retq

<zwei>:
               	movl	$0x2, %eax
               	retq

<main>:
               	pushq	%rax
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x6, %eax
               	jne	<addr>
               	cmpl	$0x6, %eax
               	jne	<addr>
               	movl	$0x2a, <rip> # <addr>
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	movl	<rip>, %ecx # <addr>
               	cmpl	$0x6, %ecx
               	jne	<addr>
               	cmpl	$0x6, %ecx
               	jne	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%r11
               	retq
               	callq	*<rip> # <addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	callq	*<rip> # <addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	callq	*<rip> # <addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%r11
               	retq
               	callq	*<rip> # <addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	callq	*<rip> # <addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x16, %eax
               	popq	%r11
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x2, %eax
               	addl	$0x7, %eax
               	cmpl	$0xf, %eax
               	je	<addr>
               	movl	$0x17, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	movl	$0x9, %eax
               	popq	%r11
               	retq
               	movl	$0x7, %eax
               	popq	%r11
               	retq
