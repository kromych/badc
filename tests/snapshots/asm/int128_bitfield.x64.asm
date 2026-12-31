
int128_bitfield.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0xfffffffff, %r11      # imm = 0xFFFFFFFFF
               	andq	%r11, %rcx
               	cmpq	$0x1234, %rax           # imm = 0x1234
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	movabsq	$0x800000000, %r11      # imm = 0x800000000
               	movq	%rcx, %rax
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0xfffffffff, %rdx      # imm = 0xFFFFFFFFF
               	andq	%rax, %rdx
               	cmpq	$0x7, %rcx
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	shrq	$0x24, %rax
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	movzbq	<rip>, %rcx # <addr>
               	shlq	$0x20, %rcx
               	orq	%rcx, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	cmpq	$-0x3, %rax
               	je	<addr>
               	movl	$0x79, %eax
               	retq
               	cmpl	$-0x1, %ecx
               	je	<addr>
               	movl	$0x7a, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	retq
