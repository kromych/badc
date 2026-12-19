
file_scope_asm_rept_type_size.x64:	file format elf64-x86-64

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
               	pushq	%rax
               	leaq	<rip>, %rax # <addr>
               	cmpb	$0x4, (%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	cmpb	$0x4, 0x1(%rax)
               	jne	<addr>
               	cmpb	$0x4, 0x2(%rax)
               	jne	<addr>
               	cmpb	$0x7, 0x3(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	cmpb	$0x7, 0x4(%rax)
               	jne	<addr>
               	cmpb	$0x7, 0x5(%rax)
               	jne	<addr>
               	cmpb	$0x7, 0x6(%rax)
               	jne	<addr>
               	cmpb	$0x7, 0x7(%rax)
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x8, (%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x2a, %eax
               	popq	%r11
               	retq
               	addb	%al, (%rax)
               	addb	%al, (%rax)
               	addb	%al, (%rax)
               	addb	%al, (%rsp,%rax)

<rept_run>:
  <addr>: 04 04 04 07 07 07 07 07         ........

<rept_run_len>:
               	orb	%al, (%rax)
               	addb	%al, (%rax)
