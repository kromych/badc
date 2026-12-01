
ipa_const_param_after_fold.x64:	file format elf64-x86-64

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

<fill>:
               	movl	<rip>, %eax # <addr>
               	addq	%rdi, %rax
               	movl	%eax, %eax
               	retq

<fill_first>:
               	testq	%rsi, %rsi
               	je	<addr>
               	xorl	%esi, %esi
               	jmp	<addr>
               	movq	$-0x16, %rax
               	retq

<main>:
               	pushq	%rax
               	movl	$0x100, %ecx            # imm = 0x100
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rsi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm0, (%rsi)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movl	$0x5, %edi
               	xorl	%esi, %esi
               	xorl	%edx, %edx
               	vzeroupper
               	callq	<addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	vzeroupper
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	vzeroupper
               	popq	%r11
               	retq
