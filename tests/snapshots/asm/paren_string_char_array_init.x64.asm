
paren_string_char_array_init.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rdx # <addr>
               	cmpb	$0x6e, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5f, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x73, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi
               	leaq	<rip>, %rdi
               	cmpb	$0x0, (%rsi,%rax)
               	je	<addr>
               	movzbq	0x8(%rdx,%rax), %r8
               	movsbq	(%rdi,%rax), %rcx
               	andl	$0xff, %ecx
               	nop
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rsi,%rax)
               	jne	<addr>
               	cmpb	$0x68, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x6f, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpb	$0x77, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x64, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpb	$0x70, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x6e, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	xorl	%eax, %eax
               	retq
               	movl	$0x3, %eax
               	retq
