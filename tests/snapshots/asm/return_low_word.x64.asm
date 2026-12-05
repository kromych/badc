
return_low_word.x64:	file format elf64-x86-64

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

<square>:
               	imulq	%rdi, %rdi
               	movq	%rdi, %rax
               	retq

<through_ptr>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	callq	*%rax
               	movslq	%eax, %rax
               	popq	%r11
               	retq

<main>:
               	pushq	%rax
               	leaq	-<rip>, %rdi # <addr>
               	movl	$0x10000, %esi          # imm = 0x10000
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%r11
               	retq
               	leaq	-<rip>, %rdi # <addr>
               	movl	$0xb505, %esi           # imm = 0xB505
               	callq	<addr>
               	cmpq	$-0x7fffede7, %rax      # imm = 0x80001219
               	je	<addr>
               	movl	$0x11, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
