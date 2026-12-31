
tentative_array_definition.x64:	file format elf64-x86-64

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

<take_never>:
               	leaq	<rip>, %rax # <addr>
               	retq

<main>:
               	pushq	%rax
               	xorl	%eax, %eax
               	cmpb	$0x0, <rip> # <addr>
               	setne	%sil
               	movzbq	%sil, %rsi
               	leaq	<rip>, %rcx # <addr>
               	movsbq	<rip>, %rdx # <addr>
               	movq	%rsi, %rdi
               	orq	$0x4, %rdi
               	cmpl	$0x68, %edx
               	cmovneq	%rdi, %rsi
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rdi # <addr>
               	cmpb	$0x0, (%rdx,%rax)
               	je	<addr>
               	movsbq	%cs:(%rcx,%rax), %r8
               	movsbq	(%rdi,%rax), %r9
               	movq	%rsi, %r10
               	orq	$0x8, %r10
               	cmpl	%r9d, %r8d
               	cmovneq	%r10, %rsi
               	incq	%rax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
